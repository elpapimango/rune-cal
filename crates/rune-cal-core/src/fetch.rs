//! Downloads a feed. Error messages are written here, by hand, and never contain the address,
//! its credentials or the server's own text: the address is a secret and errors get shown and logged.

use std::fmt;
use std::time::Duration;

const MAX_BODY: u64 = 64 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FetchError(String);

impl FetchError {
    pub fn new(msg: impl Into<String>) -> Self {
        FetchError(msg.into())
    }
}

impl fmt::Display for FetchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for FetchError {}

pub enum Fetched {
    NotModified,
    Body { bytes: Vec<u8>, etag: Option<String> },
}

/// `webcal://` becomes `https://`. Plain `http://` is accepted only for this computer (tests,
/// local proxies such as an iCal mirror); anything else must be https.
pub fn normalize_url(raw: &str) -> Result<String, FetchError> {
    let raw = raw.trim();
    let lower = raw.to_ascii_lowercase();
    if lower.starts_with("webcal://") {
        return Ok(format!("https://{}", &raw["webcal://".len()..]));
    }
    // The scheme is rewritten in lowercase so every later check can compare it plainly.
    if lower.starts_with("https://") {
        return Ok(format!("https://{}", &raw["https://".len()..]));
    }
    if let Some(rest) = lower.strip_prefix("http://") {
        let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
        let host = authority.rsplit('@').next().unwrap_or("");
        let host = host.rsplit_once(':').map_or(host, |(h, _)| h);
        if matches!(host, "localhost" | "127.0.0.1" | "[::1]") {
            return Ok(format!("http://{}", &raw["http://".len()..]));
        }
        return Err(FetchError::new("The address must start with https:// (or webcal://)"));
    }
    Err(FetchError::new("The address is not a web address"))
}

const MAX_REDIRECTS: usize = 5;

pub fn fetch(url: &str, etag: Option<&str>) -> Result<Fetched, FetchError> {
    let mut url = normalize_url(url)?;
    let tls = ureq::tls::TlsConfig::builder().provider(ureq::tls::TlsProvider::NativeTls).build();
    // Redirects are followed here, not by ureq, so every hop is checked like the first address:
    // https never falls back to http, and http stays on this computer.
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .tls_config(tls)
        .http_status_as_error(false)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(90)))
        .timeout_connect(Some(Duration::from_secs(15)))
        .build()
        .into();
    for _ in 0..=MAX_REDIRECTS {
        let mut req = agent.get(&url);
        if let Some(e) = etag {
            req = req.header("If-None-Match", e);
        }
        let mut resp = req.call().map_err(|e| FetchError::new(describe(&e)))?;
        match resp.status().as_u16() {
            301 | 302 | 303 | 307 | 308 => {
                let target = resp
                    .headers()
                    .get("location")
                    .and_then(|v| v.to_str().ok())
                    .ok_or_else(|| FetchError::new("The server redirected without saying where"))?;
                let next = resolve_redirect(&url, target)?;
                if url.starts_with("https://") && !next.starts_with("https://") {
                    return Err(FetchError::new("The server redirected from https to an insecure address; refusing"));
                }
                url = next;
            }
            304 => return Ok(Fetched::NotModified),
            200 => {
                let etag = resp.headers().get("etag").and_then(|v| v.to_str().ok()).map(str::to_string);
                let bytes = resp
                    .body_mut()
                    .with_config()
                    .limit(MAX_BODY)
                    .read_to_vec()
                    .map_err(|_| FetchError::new("The download was interrupted or is too large"))?;
                return Ok(Fetched::Body { bytes, etag });
            }
            401 | 403 => return Err(FetchError::new(format!("The server refused access (HTTP {})", resp.status().as_u16()))),
            404 | 410 => return Err(FetchError::new(format!("The server has no calendar at this address (HTTP {})", resp.status().as_u16()))),
            code => return Err(FetchError::new(format!("The server answered HTTP {code}"))),
        }
    }
    Err(FetchError::new("The server redirected too many times"))
}

/// The absolute, validated address a `Location` header points to.
fn resolve_redirect(base: &str, location: &str) -> Result<String, FetchError> {
    let location = location.trim();
    let absolute = if location.contains("://") {
        location.to_string()
    } else {
        let scheme_end = base.find("://").map_or(0, |i| i + 3);
        let origin_end = base[scheme_end..].find('/').map_or(base.len(), |i| scheme_end + i);
        if let Some(path) = location.strip_prefix('/') {
            format!("{}/{}", &base[..origin_end], path)
        } else {
            let dir_end = base.rfind('/').filter(|&i| i >= origin_end).map_or(origin_end, |i| i + 1);
            let dir = &base[..dir_end];
            format!("{}{}{}", dir, if dir.ends_with('/') { "" } else { "/" }, location)
        }
    };
    normalize_url(&absolute)
}

/// Fixed wording per kind of failure. `ureq`'s own messages quote the address.
pub(crate) fn describe(e: &ureq::Error) -> &'static str {
    use ureq::Error::*;
    match e {
        Timeout(_) => "The server took too long to answer",
        HostNotFound => "The server's name could not be found; check the network connection",
        ConnectionFailed => "Could not connect to the server",
        Tls(_) | Pem(_) => "A secure connection could not be made",
        _ => "The calendar could not be downloaded",
    }
}
