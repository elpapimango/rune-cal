//! Which sources exist: `sources.toml` beside the settings. It holds names, colours and
//! timing only. The address (and any password) is a secret and lives in the credential store.

use std::io;
use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::model::SourceId;
use crate::sync::{SourceConfig, SourceKind, SourceManager};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredSource {
    pub id: String,
    pub name: String,
    /// `ical`, later `caldav` and `rss`.
    pub kind: String,
    /// Absent follows the default; 0 means only when asked.
    pub poll_minutes: Option<u32>,
    pub enabled: bool,
    pub visible: bool,
    pub color: Option<u32>,
}

impl StoredSource {
    pub fn to_config(&self) -> SourceConfig {
        SourceConfig {
            id: SourceId(self.id.clone()),
            name: self.name.clone(),
            kind: match self.kind.as_str() {
                "caldav" => SourceKind::CalDav,
                "rss" => SourceKind::Rss,
                _ => SourceKind::Ical,
            },
            poll: self.poll_minutes.map(|m| Duration::from_secs(u64::from(m) * 60)),
            enabled: self.enabled,
            secret_key: format!("source-{}", self.id),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourcesFile {
    #[serde(default)]
    pub source: Vec<StoredSource>,
}

impl SourcesFile {
    /// A missing file is an empty list; a damaged one is moved to `<name>.bad` and replaced by an empty list.
    pub fn load(path: &Path) -> Self {
        let Ok(text) = std::fs::read_to_string(path) else { return Self::default() };
        match toml::from_str(&text) {
            Ok(f) => f,
            Err(_) => {
                let mut bad = path.as_os_str().to_owned();
                bad.push(".bad");
                let _ = std::fs::rename(path, bad);
                Self::default()
            }
        }
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, toml::to_string(self).map_err(io::Error::other)?)?;
        std::fs::rename(&tmp, path)
    }

    /// Hands the saved colours and visibility to a manager built from these sources.
    pub fn apply(&self, m: &SourceManager) {
        for s in &self.source {
            let id = SourceId(s.id.clone());
            if let Some(c) = s.color {
                m.set_color(&id, c);
            }
            m.set_visible(&id, s.visible);
        }
    }
}
