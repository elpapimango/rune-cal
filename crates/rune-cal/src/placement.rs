//! Where the window opens: above the taskbar, under the pointer if it was launched from there.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// Returns `(x, y, width, height)` in physical pixels. `work` is the screen minus the taskbar;
/// `cursor` is the pointer when the window was created. A pointer below the work area is on the
/// taskbar, so the window centres on it; otherwise it centres on the screen. Always sits just
/// above the bottom of the work area.
pub fn place(work: Rect, cursor: Option<(i32, i32)>, size: (i32, i32), margin: i32) -> (i32, i32, i32, i32) {
    let w = size.0.min(work.right - work.left - 2 * margin);
    let h = size.1.min(work.bottom - work.top - 2 * margin);
    let y = work.bottom - h - margin;
    let x = match cursor {
        Some((cx, cy)) if cy >= work.bottom => (cx - w / 2).clamp(work.left + margin, work.right - w - margin),
        _ => work.left + (work.right - work.left - w) / 2,
    };
    (x, y, w, h)
}

/// Space between the panel and the taskbar, in logical pixels (as the Microsoft 365 panel has it).
pub const GAP: f32 = 8.0;

/// Where to put a window whose outer rectangle carries an invisible resize frame, so that the
/// part that shows (`visible`) lands where `place` wants it.
pub fn snap(work: Rect, cursor: Option<(i32, i32)>, outer: Rect, visible: Rect, margin: i32) -> (i32, i32) {
    let size = (visible.right - visible.left, visible.bottom - visible.top);
    let (x, y, ..) = place(work, cursor, size, margin);
    (x - (visible.left - outer.left), y - (visible.top - outer.top))
}

/// Whether a taskbar button (as Windows' UI Automation names it) is this app's.
pub fn is_our_taskbar_button(name: &str, automation_id: &str) -> bool {
    let (n, id) = (name.to_lowercase(), automation_id.to_lowercase());
    n.starts_with("rune-cal") || id.contains("runecal") || id.contains("rune-cal")
}

#[cfg(windows)]
pub mod win {
    use super::Rect;
    use windows_sys::Win32::Foundation::{POINT, RECT};
    use windows_sys::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForSystem, SetProcessDpiAwarenessContext};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetCursorPos, SPI_GETWORKAREA, SystemParametersInfoW};

    /// Makes the coordinates below physical pixels. Harmless if the process is already aware.
    pub fn make_dpi_aware() {
        unsafe {
            SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        }
    }

    pub fn work_area() -> Option<Rect> {
        let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        let ok = unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut r as *mut RECT).cast(), 0) };
        (ok != 0).then_some(Rect { left: r.left, top: r.top, right: r.right, bottom: r.bottom })
    }

    /// The bounding box of this app's button on the taskbar, found through UI Automation, so the
    /// window can open above it without anyone moving the mouse. `None` when there is no such
    /// button (an unpinned app that is not running yet) or Windows will not say.
    pub fn taskbar_icon() -> Option<Rect> {
        use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx};
        use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation, TreeScope_Descendants};
        use windows::Win32::UI::WindowsAndMessaging::FindWindowW;
        use windows::core::w;
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let ui: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
            let all = ui.CreateTrueCondition().ok()?;
            for class in [w!("Shell_TrayWnd"), w!("Shell_SecondaryTrayWnd")] {
                let Ok(hwnd) = FindWindowW(class, None) else { continue };
                let Ok(root) = ui.ElementFromHandle(hwnd) else { continue };
                let Ok(found) = root.FindAll(TreeScope_Descendants, &all) else { continue };
                for i in 0..found.Length().unwrap_or(0) {
                    let Ok(el) = found.GetElement(i) else { continue };
                    let name = el.CurrentName().map(|s| s.to_string()).unwrap_or_default();
                    let id = el.CurrentAutomationId().map(|s| s.to_string()).unwrap_or_default();
                    if super::is_our_taskbar_button(&name, &id)
                        && let Ok(r) = el.CurrentBoundingRectangle()
                        && r.right > r.left
                        && r.bottom > r.top
                    {
                        return Some(Rect { left: r.left, top: r.top, right: r.right, bottom: r.bottom });
                    }
                }
            }
            None
        }
    }

    /// Where the panel goes now: above the taskbar button (else under the pointer if that is on
    /// the taskbar, else centred), as `(x, y, width, height)` in physical pixels.
    pub fn panel_placement(size: (i32, i32)) -> Option<(i32, i32, i32, i32)> {
        Some(super::place(work_area()?, anchor(), size, gap()))
    }

    fn anchor() -> Option<(i32, i32)> {
        taskbar_icon().map(|r| ((r.left + r.right) / 2, (r.top + r.bottom) / 2)).or_else(cursor)
    }

    fn gap() -> i32 {
        (super::GAP * scale()).round() as i32
    }

    /// Moves the foreground window (ours, just after it took focus) above the taskbar button,
    /// keeping its size.
    pub fn move_foreground_above_taskbar() {
        use windows_sys::Win32::Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowRect, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos};
        unsafe {
            let hwnd = GetForegroundWindow();
            let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            if hwnd.is_null() || GetWindowRect(hwnd, &mut r) == 0 {
                return;
            }
            // The frame Windows draws; the window rectangle is larger by its invisible borders.
            let mut v = r;
            if DwmGetWindowAttribute(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS as u32, (&mut v as *mut RECT).cast(), size_of::<RECT>() as u32) != 0 {
                v = r;
            }
            let rect = |r: RECT| Rect { left: r.left, top: r.top, right: r.right, bottom: r.bottom };
            if let Some(work) = work_area() {
                let (x, y) = super::snap(work, anchor(), rect(r), rect(v), gap());
                SetWindowPos(hwnd, std::ptr::null_mut(), x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            }
        }
    }

    /// Keeps the foreground window (ours, when its pin button was just pressed) above others.
    pub fn set_foreground_topmost(on: bool) {
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos};
        unsafe {
            let hwnd = GetForegroundWindow();
            if !hwnd.is_null() {
                SetWindowPos(hwnd, if on { HWND_TOPMOST } else { HWND_NOTOPMOST }, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
        }
    }

    pub fn cursor() -> Option<(i32, i32)> {
        let mut p = POINT { x: 0, y: 0 };
        (unsafe { GetCursorPos(&mut p) } != 0).then_some((p.x, p.y))
    }

    pub fn scale() -> f32 {
        unsafe { GetDpiForSystem() as f32 / 96.0 }
    }
}
