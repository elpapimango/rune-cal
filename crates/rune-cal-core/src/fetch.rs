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
    if lower.starts_with("https://") {
        return Ok(raw.to_string());
    }
    if let Some(rest) = lower.strip_prefix("http://") {
        let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
        let host = authority.rsplit('@').next().unwrap_or("");
        let host = host.rsplit_once(':').map_or(host, |(h, _)| h);
        if matches!(host, "localhost" | "127.0.0.1" | "[::1]") {
            return Ok(raw.to_string());
        }
        return Err(FetchError::new("The address must start with https:// (or webcal://)"));
    }
    Err(FetchError::new("The address is not a web address"))
}

pub fn fetch(url: &str, etag: Option<&str>) -> Result<Fetched, FetchError> {
    let url = normalize_url(url)?;
    let tls = ureq::tls::TlsConfig::builder().provider(ureq::tls::TlsProvider::NativeTls).build();
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .tls_config(tls)
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(90)))
        .timeout_connect(Some(Duration::from_secs(15)))
        .build()
        .into();
    let mut req = agent.get(&url);
    if let Some(e) = etag {
        req = req.header("If-None-Match", e);
    }
    let mut resp = req.call().map_err(|e| FetchError::new(describe(&e)))?;
    match resp.status().as_u16() {
        304 => Ok(Fetched::NotModified),
        200 => {
            let etag = resp.headers().get("etag").and_then(|v| v.to_str().ok()).map(str::to_string);
            let bytes = resp
                .body_mut()
                .with_config()
                .limit(MAX_BODY)
                .read_to_vec()
                .map_err(|_| FetchError::new("The download was interrupted or is too large"))?;
            Ok(Fetched::Body { bytes, etag })
        }
        401 | 403 => Err(FetchError::new(format!("The server refused access (HTTP {})", resp.status().as_u16()))),
        404 | 410 => Err(FetchError::new(format!("The server has no calendar at this address (HTTP {})", resp.status().as_u16()))),
        code => Err(FetchError::new(format!("The server answered HTTP {code}"))),
    }
}

/// Fixed wording per kind of failure. `ureq`'s own messages quote the address.
fn describe(e: &ureq::Error) -> &'static str {
    use ureq::Error::*;
    match e {
        Timeout(_) => "The server took too long to answer",
        HostNotFound => "The server's name could not be found; check the network connection",
        ConnectionFailed => "Could not connect to the server",
        Tls(_) | Pem(_) => "A secure connection could not be made",
        _ => "The calendar could not be downloaded",
    }
}
