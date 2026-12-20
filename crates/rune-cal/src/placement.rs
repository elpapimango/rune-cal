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

    pub fn cursor() -> Option<(i32, i32)> {
        let mut p = POINT { x: 0, y: 0 };
        (unsafe { GetCursorPos(&mut p) } != 0).then_some((p.x, p.y))
    }

    pub fn scale() -> f32 {
        unsafe { GetDpiForSystem() as f32 / 96.0 }
    }
}
