//! The last good copy of each feed, so the app shows events at once on start and keeps showing
//! them when the network or the server is down. Holds the feed body and its ETag, never the address.

use std::io;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Meta {
    pub etag: Option<String>,
    /// Unix seconds of the last successful fetch.
    pub last_ok: Option<i64>,
}

pub struct Cache {
    root: PathBuf,
}

/// A folder name that cannot leave the cache folder and cannot collide: readable characters
/// plus a hash of the exact id.
fn folder_name(id: &str) -> String {
    let safe: String = id.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).take(40).collect();
    let mut h: u64 = 0xcbf29ce484222325;
    for b in id.bytes() {
        h = (h ^ u64::from(b)).wrapping_mul(0x100000001b3);
    }
    format!("{safe}-{h:016x}")
}

impl Cache {
    pub fn new(root: PathBuf) -> Self {
        Cache { root }
    }

    fn dir(&self, id: &str) -> PathBuf {
        self.root.join(folder_name(id))
    }

    pub fn store(&self, id: &str, body: &[u8], meta: &Meta) -> io::Result<()> {
        let dir = self.dir(id);
        std::fs::create_dir_all(&dir)?;
        write_atomic(&dir.join("meta.toml"), toml::to_string(meta).map_err(io::Error::other)?.as_bytes())?;
        write_atomic(&dir.join("feed.ics"), body)
    }

    pub fn remove(&self, id: &str) {
        let _ = std::fs::remove_dir_all(self.dir(id));
    }

    /// The cached body, and its metadata (defaults when that file is missing or damaged).
    pub fn load(&self, id: &str) -> Option<(Vec<u8>, Meta)> {
        let dir = self.dir(id);
        let body = std::fs::read(dir.join("feed.ics")).ok()?;
        let meta = std::fs::read_to_string(dir.join("meta.toml")).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default();
        Some((body, meta))
    }
}

fn write_atomic(path: &std::path::Path, data: &[u8]) -> io::Result<()> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, data)?;
    std::fs::rename(&tmp, path)
}
