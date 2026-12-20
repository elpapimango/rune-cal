//! Start with Windows: one value in `HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run`.
//! The registry sits behind `RunKey` so tests never touch the real one.

use std::io;
use std::path::Path;

pub const VALUE_NAME: &str = "rune-cal";

pub trait RunKey: Send + Sync {
    fn get(&self, name: &str) -> Option<String>;
    fn set(&self, name: &str, value: &str) -> io::Result<()>;
    fn remove(&self, name: &str) -> io::Result<()>;
}

/// What Windows runs at sign-in: the program, quoted, started minimized.
pub fn command_line(exe: &Path) -> String {
    format!("\"{}\" --minimized", exe.display())
}

pub fn is_enabled(key: &dyn RunKey) -> bool {
    key.get(VALUE_NAME).is_some()
}

pub fn apply(key: &dyn RunKey, enabled: bool, exe: &Path) -> io::Result<()> {
    if enabled { key.set(VALUE_NAME, &command_line(exe)) } else { key.remove(VALUE_NAME) }
}

#[cfg(windows)]
pub use win::HkcuRun;

#[cfg(windows)]
mod win {
    use super::RunKey;
    use std::io;
    use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
    use windows_sys::Win32::System::Registry::{HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_SZ, RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW};

    pub struct HkcuRun;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn open(access: u32) -> io::Result<HKEY> {
        let path = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
        let mut key: HKEY = std::ptr::null_mut();
        let rc = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, path.as_ptr(), 0, access, &mut key) };
        if rc == ERROR_SUCCESS { Ok(key) } else { Err(io::Error::from_raw_os_error(rc as i32)) }
    }

    impl RunKey for HkcuRun {
        fn get(&self, name: &str) -> Option<String> {
            let key = open(KEY_READ).ok()?;
            let n = wide(name);
            let mut len = 0u32;
            let mut out = None;
            unsafe {
                if RegQueryValueExW(key, n.as_ptr(), std::ptr::null(), std::ptr::null_mut(), std::ptr::null_mut(), &mut len) == ERROR_SUCCESS && len > 0 {
                    let mut buf = vec![0u16; (len as usize).div_ceil(2)];
                    let mut len2 = len;
                    if RegQueryValueExW(key, n.as_ptr(), std::ptr::null(), std::ptr::null_mut(), buf.as_mut_ptr().cast(), &mut len2) == ERROR_SUCCESS {
                        while buf.last() == Some(&0) {
                            buf.pop();
                        }
                        out = Some(String::from_utf16_lossy(&buf));
                    }
                }
                RegCloseKey(key);
            }
            out
        }

        fn set(&self, name: &str, value: &str) -> io::Result<()> {
            let key = open(KEY_SET_VALUE)?;
            let (n, v) = (wide(name), wide(value));
            let rc = unsafe { RegSetValueExW(key, n.as_ptr(), 0, REG_SZ, v.as_ptr().cast(), (v.len() * 2) as u32) };
            unsafe { RegCloseKey(key) };
            if rc == ERROR_SUCCESS { Ok(()) } else { Err(io::Error::from_raw_os_error(rc as i32)) }
        }

        fn remove(&self, name: &str) -> io::Result<()> {
            let key = open(KEY_SET_VALUE)?;
            let n = wide(name);
            let rc = unsafe { RegDeleteValueW(key, n.as_ptr()) };
            unsafe { RegCloseKey(key) };
            if rc == ERROR_SUCCESS || rc == ERROR_FILE_NOT_FOUND { Ok(()) } else { Err(io::Error::from_raw_os_error(rc as i32)) }
        }
    }
}
