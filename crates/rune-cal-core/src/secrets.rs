//! Where feed addresses and passwords live: Windows Credential Manager, never a file of ours.

use std::collections::HashMap;
use std::io;
use std::sync::Mutex;

pub trait SecretStore: Send + Sync {
    fn get(&self, key: &str) -> Option<String>;
    fn set(&self, key: &str, value: &str) -> io::Result<()>;
    fn delete(&self, key: &str) -> io::Result<()>;
}

impl<T: SecretStore + ?Sized> SecretStore for std::sync::Arc<T> {
    fn get(&self, key: &str) -> Option<String> {
        (**self).get(key)
    }
    fn set(&self, key: &str, value: &str) -> io::Result<()> {
        (**self).set(key, value)
    }
    fn delete(&self, key: &str) -> io::Result<()> {
        (**self).delete(key)
    }
}

/// For tests, and as the fallback where there is no credential store.
#[derive(Default)]
pub struct InMemoryStore {
    map: Mutex<HashMap<String, String>>,
}

impl SecretStore for InMemoryStore {
    fn get(&self, key: &str) -> Option<String> {
        self.map.lock().ok()?.get(key).cloned()
    }
    fn set(&self, key: &str, value: &str) -> io::Result<()> {
        self.map.lock().map_err(|_| io::Error::other("lock"))?.insert(key.into(), value.into());
        Ok(())
    }
    fn delete(&self, key: &str) -> io::Result<()> {
        self.map.lock().map_err(|_| io::Error::other("lock"))?.remove(key);
        Ok(())
    }
}

#[cfg(windows)]
pub use win::WindowsCredentialStore;

#[cfg(windows)]
mod win {
    use super::SecretStore;
    use std::io;
    use windows_sys::Win32::Foundation::{ERROR_NOT_FOUND, GetLastError};
    use windows_sys::Win32::Security::Credentials::{CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree, CredReadW, CredWriteW};

    /// Generic credentials named `rune-cal:<key>`, kept by Windows for this user only.
    pub struct WindowsCredentialStore;

    fn target(key: &str) -> Vec<u16> {
        format!("rune-cal:{key}").encode_utf16().chain(std::iter::once(0)).collect()
    }

    impl SecretStore for WindowsCredentialStore {
        fn get(&self, key: &str) -> Option<String> {
            let name = target(key);
            let mut out: *mut CREDENTIALW = std::ptr::null_mut();
            unsafe {
                if CredReadW(name.as_ptr(), CRED_TYPE_GENERIC, 0, &mut out) == 0 || out.is_null() {
                    return None;
                }
                let c = &*out;
                let bytes = std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize);
                let value = String::from_utf8(bytes.to_vec()).ok();
                CredFree(out.cast());
                value
            }
        }

        fn set(&self, key: &str, value: &str) -> io::Result<()> {
            let mut name = target(key);
            let mut blob = value.as_bytes().to_vec();
            let cred = CREDENTIALW {
                Flags: 0,
                Type: CRED_TYPE_GENERIC,
                TargetName: name.as_mut_ptr(),
                Comment: std::ptr::null_mut(),
                LastWritten: windows_sys::Win32::Foundation::FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 },
                CredentialBlobSize: blob.len() as u32,
                CredentialBlob: blob.as_mut_ptr(),
                Persist: CRED_PERSIST_LOCAL_MACHINE,
                AttributeCount: 0,
                Attributes: std::ptr::null_mut(),
                TargetAlias: std::ptr::null_mut(),
                UserName: std::ptr::null_mut(),
            };
            if unsafe { CredWriteW(&cred, 0) } == 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
        }

        fn delete(&self, key: &str) -> io::Result<()> {
            let name = target(key);
            if unsafe { CredDeleteW(name.as_ptr(), CRED_TYPE_GENERIC, 0) } == 0 {
                return if unsafe { GetLastError() } == ERROR_NOT_FOUND { Ok(()) } else { Err(io::Error::last_os_error()) };
            }
            Ok(())
        }
    }
}
