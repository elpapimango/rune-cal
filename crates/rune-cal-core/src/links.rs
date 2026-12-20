//! Which links the app will hand to Windows, and the Teams/Zoom rewrites that open the installed apps.

use crate::ical::is_trusted_meeting_url;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkAction {
    Open(String),
    Refuse,
}

const MAX_LEN: usize = 2048;

/// Decides what to do with a link from calendar data. Only a short allowlist of schemes is opened;
/// the rest (`file:`, `javascript:`, `ms-msdt:`, paths...) is refused. With `teams_zoom_in_app`,
/// Teams and Zoom meeting links become `msteams://` and `zoommtg://` so the desktop apps open.
pub fn classify_link(url: &str, teams_zoom_in_app: bool) -> LinkAction {
    let url = url.trim();
    if url.is_empty() || url.len() > MAX_LEN || url.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return LinkAction::Refuse;
    }
    let Some((scheme, rest)) = url.split_once(':') else { return LinkAction::Refuse };
    let scheme = scheme.to_ascii_lowercase();
    match scheme.as_str() {
        "https" | "http" => {
            let Some(after) = rest.strip_prefix("//") else { return LinkAction::Refuse };
            if after.is_empty() || after.starts_with('/') {
                return LinkAction::Refuse;
            }
            let normal = format!("{scheme}://{after}");
            if teams_zoom_in_app
                && scheme == "https"
                && let Some(app) = rewrite(&normal)
            {
                return LinkAction::Open(app);
            }
            LinkAction::Open(normal)
        }
        "mailto" | "tel" if !rest.is_empty() && !rest.starts_with("//") => LinkAction::Open(format!("{scheme}:{rest}")),
        "msteams" | "zoommtg" if rest.starts_with("//") && rest.len() > 2 => LinkAction::Open(format!("{scheme}:{rest}")),
        _ => LinkAction::Refuse,
    }
}

fn rewrite(url: &str) -> Option<String> {
    if !is_trusted_meeting_url(url) {
        return None;
    }
    let rest = url.strip_prefix("https://")?;
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (host, path_query) = (rest[..end].to_ascii_lowercase(), &rest[end..]);
    if host == "teams.microsoft.com" {
        return Some(format!("msteams://{host}{path_query}"));
    }
    if host == "zoom.us" || host.ends_with(".zoom.us") {
        let after = path_query.strip_prefix("/j/")?;
        let id_end = after.find(['/', '?', '#']).unwrap_or(after.len());
        let id = &after[..id_end];
        if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let pwd = after[id_end..].strip_prefix('?').and_then(|q| q.split(['&', '#']).find_map(|kv| kv.strip_prefix("pwd=")));
        return match pwd {
            None => Some(format!("zoommtg://zoom.us/join?confno={id}")),
            Some(p) if !p.is_empty() && p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-' || b == b'_') => Some(format!("zoommtg://zoom.us/join?confno={id}&pwd={p}")),
            Some(_) => None,
        };
    }
    None
}

/// The best video-meeting link in free text (a location or description): Teams, then Zoom, then
/// Google Meet; the first of equal rank wins. Only links `is_trusted_meeting_url` accepts count.
pub fn find_meeting_link(text: &str) -> Option<String> {
    let mut best: Option<(u8, String)> = None;
    let mut from = 0;
    while let Some(i) = text[from..].find("https://") {
        let start = from + i;
        let tail = &text[start..];
        let end = tail.find(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '<' | '>' | ')' | ']')).unwrap_or(tail.len());
        let cand = tail[..end].trim_end_matches(['.', ',', ';', ':', '!']);
        if is_trusted_meeting_url(cand) {
            let rank = if cand.contains("teams.") {
                0
            } else if cand.contains("zoom.us") {
                1
            } else {
                2
            };
            if best.as_ref().is_none_or(|(r, _)| rank < *r) {
                best = Some((rank, cand.to_string()));
            }
        }
        from = start + "https://".len();
    }
    best.map(|(_, u)| u)
}
