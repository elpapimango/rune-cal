//! CalDAV (iCloud, Nextcloud, Fastmail...): finds the account's calendars and downloads their events.
//!
//! Read-only: PROPFIND to discover, REPORT calendar-query to download. Basic authentication, so
//! every request goes to the address the user typed and nowhere else: an address the server names
//! in a response must be on the same host and port, or it is refused. Error messages are fixed
//! text; they never contain the address, the user name or the password.

use std::collections::HashMap;
use std::time::Duration;

use quick_xml::Reader;
use quick_xml::events::Event as Xml;

use crate::fetch::{FetchError, describe, normalize_url};
use crate::model::{CalendarId, CalendarInfo, SourceId};
use crate::sync::palette_color;

const MAX_BODY: u64 = 64 * 1024 * 1024;
const MAX_CALENDARS: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CalDavAccount {
    pub url: String,
    pub user: String,
    pub password: String,
}

const SEP: char = '\u{1f}';

impl CalDavAccount {
    /// One string for the credential store (the three parts together are the secret).
    pub fn to_secret(&self) -> String {
        format!("caldav1{SEP}{}{SEP}{}{SEP}{}", self.url, self.user, self.password)
    }

    pub fn parse(secret: &str) -> Option<Self> {
        let mut it = secret.splitn(4, SEP);
        (it.next()? == "caldav1").then_some(())?;
        Some(CalDavAccount { url: it.next()?.to_string(), user: it.next()?.to_string(), password: it.next()?.to_string() })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteCalendar {
    /// The calendar's path on the server.
    pub href: String,
    pub name: String,
    pub color: Option<u32>,
    /// `getctag` or, failing that, the `sync-token`: changes whenever the calendar does.
    pub tag: Option<String>,
}

/// The calendars as the rest of the app sees them: one `CalendarInfo` each, with its own colour.
pub fn to_calendar_infos(source: &SourceId, cals: &[RemoteCalendar]) -> Vec<CalendarInfo> {
    cals.iter()
        .enumerate()
        .map(|(n, c)| CalendarInfo {
            id: CalendarId(format!("{}:{}", source.0, c.href)),
            source: source.clone(),
            name: if c.name.trim().is_empty() { "Calendar".into() } else { c.name.clone() },
            color: c.color.unwrap_or_else(|| palette_color(n + 1)),
            visible: true,
        })
        .collect()
}

// ---- HTTP ---------------------------------------------------------------------------------

struct Origin {
    scheme: String,
    authority: String,
}

impl Origin {
    fn of(url: &str) -> Option<(Origin, String)> {
        let (scheme, rest) = url.split_once("://")?;
        let end = rest.find('/').unwrap_or(rest.len());
        let path = if end == rest.len() { "/".to_string() } else { rest[end..].to_string() };
        Some((Origin { scheme: scheme.to_string(), authority: rest[..end].to_ascii_lowercase() }, path))
    }

    fn url(&self, path: &str) -> String {
        format!("{}://{}{}", self.scheme, self.authority, path)
    }

    /// A path from the server, or a full address that must be on this origin.
    fn resolve(&self, href: &str) -> Result<String, FetchError> {
        let href = href.trim();
        if href.starts_with('/') && !href.starts_with("//") {
            return Ok(href.to_string());
        }
        if let Some((o, path)) = Origin::of(href) {
            if o.scheme.eq_ignore_ascii_case(&self.scheme) && o.authority == self.authority {
                return Ok(path);
            }
        }
        Err(FetchError::new("The server pointed to an address on another server; refusing"))
    }
}

fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in data.chunks(3) {
        let n = (u32::from(chunk[0]) << 16) | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8) | u32::from(*chunk.get(2).unwrap_or(&0));
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

struct Client {
    agent: ureq::Agent,
    origin: Origin,
    auth: String,
}

impl Client {
    fn new(acct: &CalDavAccount) -> Result<(Client, String), FetchError> {
        let url = normalize_url(&acct.url)?;
        let (origin, path) = Origin::of(&url).ok_or_else(|| FetchError::new("The address is not a web address"))?;
        let tls = ureq::tls::TlsConfig::builder().provider(ureq::tls::TlsProvider::NativeTls).build();
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .tls_config(tls)
            .http_status_as_error(false)
            .max_redirects(0)
            .allow_non_standard_methods(true)
            .timeout_global(Some(Duration::from_secs(120)))
            .timeout_connect(Some(Duration::from_secs(15)))
            .build()
            .into();
        let auth = format!("Basic {}", base64(format!("{}:{}", acct.user, acct.password).as_bytes()));
        Ok((Client { agent, origin, auth }, path))
    }

    fn request(&self, method: &str, path: &str, depth: &str, body: &str) -> Result<String, FetchError> {
        let req = ureq::http::Request::builder()
            .method(method)
            .uri(self.origin.url(path))
            .header("Authorization", &self.auth)
            .header("Depth", depth)
            .header("Content-Type", "application/xml; charset=utf-8")
            .body(body.to_string())
            .map_err(|_| FetchError::new("The address is not valid"))?;
        let mut resp = self.agent.run(req).map_err(|e| FetchError::new(describe(&e)))?;
        match resp.status().as_u16() {
            200 | 207 => resp
                .body_mut()
                .with_config()
                .limit(MAX_BODY)
                .read_to_string()
                .map_err(|_| FetchError::new("The download was interrupted or is too large")),
            401 | 403 => Err(FetchError::new("The server rejected the user name or password")),
            404 | 410 => Err(FetchError::new("The server has no calendar service at this address")),
            301 | 302 | 307 | 308 => Err(FetchError::new("The server redirected elsewhere; use its final address")),
            code => Err(FetchError::new(format!("The server answered HTTP {code}"))),
        }
    }
}

// ---- XML ----------------------------------------------------------------------------------

#[derive(Default, Debug)]
struct Resp {
    href: String,
    props: HashMap<String, String>,
    types: Vec<String>,
    comps: Vec<String>,
}

fn local(name: &[u8]) -> String {
    String::from_utf8_lossy(name).to_ascii_lowercase()
}

/// The `response` elements of a multistatus body, namespace prefixes ignored.
fn parse_multistatus(xml: &str) -> Result<Vec<Resp>, FetchError> {
    let bad = || FetchError::new("The server's answer was not understood");
    let mut reader = Reader::from_str(xml);
    let mut stack: Vec<String> = Vec::new();
    let mut out = Vec::new();
    let mut cur: Option<Resp> = None;
    loop {
        let ev = reader.read_event().map_err(|_| bad())?;
        let is_empty_tag = matches!(ev, Xml::Empty(_));
        match ev {
            Xml::Start(e) | Xml::Empty(e) => {
                let name = local(e.local_name().as_ref());
                let parent = stack.last().map(String::as_str);
                if let Some(r) = cur.as_mut() {
                    if parent == Some("resourcetype") {
                        r.types.push(name.clone());
                    }
                    if name == "comp" && parent == Some("supported-calendar-component-set") {
                        for a in e.attributes().flatten() {
                            if a.key.local_name().as_ref() == b"name" {
                                r.comps.push(String::from_utf8_lossy(&a.value).to_ascii_uppercase());
                            }
                        }
                    }
                }
                if name == "response" {
                    cur = Some(Resp::default());
                }
                stack.push(name);
                if is_empty_tag {
                    stack.pop();
                }
            }
            Xml::End(_) => {
                if stack.pop().as_deref() == Some("response") {
                    out.extend(cur.take());
                }
            }
            Xml::Text(t) => {
                let text = t.unescape().map_err(|_| bad())?.into_owned();
                add_text(&stack, cur.as_mut(), &text);
            }
            Xml::CData(t) => {
                let text = String::from_utf8_lossy(&t).into_owned();
                add_text(&stack, cur.as_mut(), &text);
            }
            Xml::Eof => break,
            _ => {}
        }
        if out.len() > 4096 {
            return Err(bad());
        }
    }
    Ok(out)
}

fn add_text(stack: &[String], cur: Option<&mut Resp>, text: &str) {
    let (Some(r), Some(leaf)) = (cur, stack.last()) else { return };
    if text.trim().is_empty() && leaf != "calendar-data" {
        return;
    }
    if leaf == "href" {
        match stack.len().checked_sub(2).map(|i| stack[i].as_str()) {
            Some("response") => r.href = text.trim().to_string(),
            Some(prop) => {
                r.props.insert(prop.to_string(), text.trim().to_string());
            }
            None => {}
        }
    } else {
        r.props.entry(leaf.clone()).or_default().push_str(if leaf == "calendar-data" { text } else { text.trim() });
    }
}

fn parse_color(s: &str) -> Option<u32> {
    let h = s.trim().strip_prefix('#')?;
    if !(h.len() == 6 || h.len() == 8) || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(&h[..6], 16).ok()
}

// ---- Discovery and download ---------------------------------------------------------------

const PROP_ROOT: &str = r#"<?xml version="1.0"?><d:propfind xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav"><d:prop><d:current-user-principal/><c:calendar-home-set/></d:prop></d:propfind>"#;
const PROP_PRINCIPAL: &str = r#"<?xml version="1.0"?><d:propfind xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav"><d:prop><c:calendar-home-set/></d:prop></d:propfind>"#;
const PROP_CALENDARS: &str = r#"<?xml version="1.0"?><d:propfind xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav" xmlns:cs="http://calendarserver.org/ns/" xmlns:ic="http://apple.com/ns/ical/"><d:prop><d:displayname/><d:resourcetype/><ic:calendar-color/><cs:getctag/><d:sync-token/><c:supported-calendar-component-set/></d:prop></d:propfind>"#;
const REPORT_EVENTS: &str = r#"<?xml version="1.0"?><c:calendar-query xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav"><d:prop><d:getetag/><c:calendar-data/></d:prop><c:filter><c:comp-filter name="VCALENDAR"><c:comp-filter name="VEVENT"/></c:comp-filter></c:filter></c:calendar-query>"#;

/// Finds the account's event calendars: the principal, its calendar home, then the calendars in it.
pub fn discover(acct: &CalDavAccount) -> Result<Vec<RemoteCalendar>, FetchError> {
    let (client, start) = Client::new(acct)?;
    let first = parse_multistatus(&client.request("PROPFIND", &start, "0", PROP_ROOT)?)?;
    let prop = |rs: &[Resp], key: &str| rs.iter().find_map(|r| r.props.get(key).filter(|v| !v.is_empty()).cloned());
    let home = if let Some(h) = prop(&first, "calendar-home-set") {
        client.origin.resolve(&h)?
    } else if let Some(p) = prop(&first, "current-user-principal") {
        let principal = client.origin.resolve(&p)?;
        let rs = parse_multistatus(&client.request("PROPFIND", &principal, "0", PROP_PRINCIPAL)?)?;
        let h = prop(&rs, "calendar-home-set").ok_or_else(|| FetchError::new("The server did not name the account's calendars"))?;
        client.origin.resolve(&h)?
    } else {
        start.clone() // the address given is itself the calendar home
    };
    let listing = parse_multistatus(&client.request("PROPFIND", &home, "1", PROP_CALENDARS)?)?;
    let mut out = Vec::new();
    for r in listing {
        let is_calendar = r.types.iter().any(|t| t == "calendar");
        let events = r.comps.is_empty() || r.comps.iter().any(|c| c == "VEVENT");
        if !is_calendar || !events {
            continue;
        }
        let href = client.origin.resolve(&r.href)?;
        out.push(RemoteCalendar {
            href,
            name: r.props.get("displayname").cloned().unwrap_or_default(),
            color: r.props.get("calendar-color").and_then(|c| parse_color(c)),
            tag: r.props.get("getctag").or_else(|| r.props.get("sync-token")).filter(|t| !t.is_empty()).cloned(),
        });
        if out.len() >= MAX_CALENDARS {
            break;
        }
    }
    Ok(out)
}

/// The calendar's events as one iCalendar body, or `None` when its tag still equals `previous_tag`.
pub fn fetch_events(acct: &CalDavAccount, cal: &RemoteCalendar, previous_tag: Option<&str>) -> Result<Option<Vec<u8>>, FetchError> {
    if let (Some(prev), Some(cur)) = (previous_tag, cal.tag.as_deref()) {
        if prev == cur {
            return Ok(None);
        }
    }
    let (client, _) = Client::new(acct)?;
    let path = client.origin.resolve(&cal.href)?;
    let xml = client.request("REPORT", &path, "1", REPORT_EVENTS)?;
    let mut body = String::new();
    for r in parse_multistatus(&xml)? {
        if let Some(data) = r.props.get("calendar-data") {
            body.push_str(data.trim_start());
            if !body.ends_with('\n') {
                body.push_str("\r\n");
            }
        }
    }
    Ok(Some(body.into_bytes()))
}
