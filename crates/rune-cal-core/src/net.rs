//! How requests leave the machine: through the proxy Windows is set to use, or directly. Also
//! the one place the HTTP client is configured.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// Set from the settings; the fetch threads read it before each request.
static DIRECT: AtomicBool = AtomicBool::new(false);

pub fn set_use_system_proxy(on: bool) {
    DIRECT.store(!on, Ordering::Relaxed);
}

/// An agent for this address. Certificates are checked against the system's own store, so a
/// company proxy that inspects HTTPS (with its certificate installed in Windows) is trusted.
pub(crate) fn agent(url: &str, timeout: Duration, any_method: bool) -> ureq::Agent {
    let tls = ureq::tls::TlsConfig::builder().provider(ureq::tls::TlsProvider::NativeTls).root_certs(ureq::tls::RootCerts::PlatformVerifier).build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        .proxy(proxy_for(url).and_then(|p| ureq::Proxy::new(&p).ok()))
        .http_status_as_error(false)
        .max_redirects(0)
        .allow_non_standard_methods(any_method)
        .timeout_global(Some(timeout))
        .timeout_connect(Some(Duration::from_secs(15)))
        .build()
        .into()
}

/// The proxy (`http://host:port`) this address should go through, or `None` to go directly.
pub fn proxy_for(url: &str) -> Option<String> {
    if DIRECT.load(Ordering::Relaxed) {
        return None;
    }
    let (scheme, host) = split(url)?;
    if matches!(host.as_str(), "localhost" | "127.0.0.1" | "[::1]") {
        return None;
    }
    system(url, &scheme, &host)
}

/// Scheme and lowercase host name (no user, no port).
fn split(url: &str) -> Option<(String, String)> {
    let (scheme, rest) = url.split_once("://")?;
    let authority = rest.split(['/', '?', '#']).next()?.rsplit('@').next()?;
    let host = match authority.rsplit_once(':') {
        Some((h, port)) if port.bytes().all(|b| b.is_ascii_digit()) => h,
        _ => authority,
    };
    Some((scheme.to_ascii_lowercase(), host.to_ascii_lowercase()))
}

/// Picks the proxy for `scheme` from a Windows proxy list: `host:port`, or
/// `http=a:80;https=b:81`, or several alternatives (the first wins).
#[cfg_attr(not(windows), allow(dead_code))]
fn pick(list: &str, scheme: &str) -> Option<String> {
    let entries = || list.split([';', ' ']).map(str::trim).filter(|e| !e.is_empty());
    let named = entries().find_map(|e| e.split_once('=').filter(|(k, _)| k.eq_ignore_ascii_case(scheme)).map(|(_, v)| v));
    let entry = named.or_else(|| entries().find(|e| !e.contains('=')))?;
    Some(if entry.contains("://") { entry.to_string() } else { format!("http://{entry}") })
}

/// Whether the Windows exception list (`*.corp.com;10.*;<local>`) covers this host.
#[cfg_attr(not(windows), allow(dead_code))]
fn bypassed(list: &str, host: &str) -> bool {
    list.split([';', ' ']).map(|e| e.trim().to_ascii_lowercase()).filter(|e| !e.is_empty()).any(|e| if e == "<local>" { !host.contains('.') } else { wildcard(&e, host) })
}

/// `*` matches any run of characters.
fn wildcard(pattern: &str, text: &str) -> bool {
    match pattern.split_once('*') {
        None => pattern == text,
        Some((head, tail)) => text.strip_prefix(head).is_some_and(|rest| (0..=rest.len()).filter(|&i| rest.is_char_boundary(i)).any(|i| wildcard(tail, &rest[i..]))),
    }
}

/// The environment variables `HTTPS_PROXY` and friends, for set-ups without a Windows setting.
fn from_env() -> Option<String> {
    ureq::Proxy::try_from_env().map(|p| p.uri().to_string())
}

#[cfg(not(windows))]
fn system(_url: &str, _scheme: &str, _host: &str) -> Option<String> {
    from_env()
}

/// What Windows is set to use: automatic detection or a setup script first, then the manual
/// proxy with its exceptions, then the environment.
#[cfg(windows)]
fn system(url: &str, scheme: &str, host: &str) -> Option<String> {
    use windows_sys::Win32::Foundation::GlobalFree;
    use windows_sys::Win32::Networking::WinHttp::*;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }
    /// Copies and frees a string WinHTTP allocated.
    unsafe fn take(p: *mut u16) -> Option<String> {
        if p.is_null() {
            return None;
        }
        // SAFETY: WinHTTP returns NUL-terminated strings that the caller frees.
        unsafe {
            let len = (0..).take_while(|&i| *p.add(i) != 0).count();
            let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, len));
            GlobalFree(p.cast());
            (!s.is_empty()).then_some(s)
        }
    }

    // SAFETY: the structures are zeroed as the API expects, strings outlive the calls, and every
    // returned string and the session handle are released.
    unsafe {
        let mut ie: WINHTTP_CURRENT_USER_IE_PROXY_CONFIG = std::mem::zeroed();
        if WinHttpGetIEProxyConfigForCurrentUser(&mut ie) == 0 {
            return from_env();
        }
        let script = take(ie.lpszAutoConfigUrl);
        let manual = take(ie.lpszProxy);
        let bypass = take(ie.lpszProxyBypass);

        if ie.fAutoDetect != 0 || script.is_some() {
            let session = WinHttpOpen(wide("rune-cal").as_ptr(), WINHTTP_ACCESS_TYPE_NO_PROXY, std::ptr::null(), std::ptr::null(), 0);
            if !session.is_null() {
                let script_w = script.as_deref().map(wide);
                let mut options: WINHTTP_AUTOPROXY_OPTIONS = std::mem::zeroed();
                if let Some(s) = &script_w {
                    options.dwFlags |= WINHTTP_AUTOPROXY_CONFIG_URL;
                    options.lpszAutoConfigUrl = s.as_ptr();
                }
                if ie.fAutoDetect != 0 {
                    options.dwFlags |= WINHTTP_AUTOPROXY_AUTO_DETECT;
                    options.dwAutoDetectFlags = WINHTTP_AUTO_DETECT_TYPE_DHCP | WINHTTP_AUTO_DETECT_TYPE_DNS_A;
                }
                options.fAutoLogonIfChallenged = 1;
                let mut info: WINHTTP_PROXY_INFO = std::mem::zeroed();
                let found = WinHttpGetProxyForUrl(session, wide(url).as_ptr(), &mut options, &mut info) != 0;
                WinHttpCloseHandle(session);
                if found {
                    let list = take(info.lpszProxy);
                    let _ = take(info.lpszProxyBypass);
                    // The script's answer is final: no proxy in it means "go directly".
                    return list.and_then(|l| pick(&l, scheme));
                }
            }
        }
        match manual {
            Some(list) if !bypass.as_deref().is_some_and(|b| bypassed(b, host)) => pick(&list, scheme),
            Some(_) => None,
            None => from_env(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_windows_proxy_list_is_read_per_scheme() {
        assert_eq!(pick("proxy.corp:8080", "https").as_deref(), Some("http://proxy.corp:8080"));
        assert_eq!(pick("http=a:80;https=b:81", "https").as_deref(), Some("http://b:81"));
        assert_eq!(pick("first:1;second:2", "https").as_deref(), Some("http://first:1"));
        assert_eq!(pick("ftp=a:21", "https"), None);
    }

    #[test]
    fn exceptions_go_direct() {
        assert!(bypassed("*.corp.com;10.*", "cal.corp.com"));
        assert!(bypassed("*.corp.com;10.*", "10.1.2.3"));
        assert!(bypassed("<local>", "intranet"));
        assert!(!bypassed("*.corp.com;<local>", "outlook.office365.com"));
    }

    #[test]
    fn no_proxy_and_local_addresses_go_direct() {
        assert_eq!(split("https://User@Example.com:8443/x?y"), Some(("https".into(), "example.com".into())));
        assert_eq!(proxy_for("http://localhost:1/x"), None);
        set_use_system_proxy(false);
        assert_eq!(proxy_for("https://example.com/"), None);
        set_use_system_proxy(true);
        let _ = proxy_for("https://example.com/"); // reads this computer's settings
    }
}
