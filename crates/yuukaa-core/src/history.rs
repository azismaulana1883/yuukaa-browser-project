use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::config::atomic_write;

const MAX_HISTORY_ENTRIES: usize = 2_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub title: String,
    pub url: String,
    pub visited_at: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HistoryStore {
    pub entries: Vec<HistoryEntry>,
}

impl HistoryStore {
    pub fn load_or_default(path: &Path) -> Self {
        let Ok(raw) = fs::read_to_string(path) else {
            return Self::default();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent).map_err(|e| format!("create history dir: {e}"))?;
        }
        let json = serde_json::to_string_pretty(&self.entries).map_err(|e| e.to_string())?;
        atomic_write(path, json.as_bytes())
    }

    /// Records a visit only when not incognito, history saving is enabled, and URL is web traffic.
    pub fn record(
        &mut self,
        title: &str,
        url: &str,
        visited_at: u64,
        incognito: bool,
        enabled: bool,
    ) -> bool {
        if incognito || !enabled {
            return false;
        }
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            return false;
        }
        // Collapse consecutive duplicate visits to keep list clean.
        if let Some(first) = self.entries.first_mut()
            && first.url == url
        {
            first.visited_at = visited_at;
            if !title.trim().is_empty() {
                first.title = title.to_string();
            }
            return true;
        }
        self.entries.insert(
            0,
            HistoryEntry {
                title: if title.trim().is_empty() {
                    url.to_string()
                } else {
                    title.to_string()
                },
                url: url.to_string(),
                visited_at,
            },
        );
        if self.entries.len() > MAX_HISTORY_ENTRIES {
            self.entries.truncate(MAX_HISTORY_ENTRIES);
        }
        true
    }

    pub fn search(&self, query: &str) -> Vec<&HistoryEntry> {
        let q = query.trim().to_ascii_lowercase();
        if q.is_empty() {
            return self.entries.iter().collect();
        }
        self.entries
            .iter()
            .filter(|e| e.title.to_ascii_lowercase().contains(&q) || e.url.to_ascii_lowercase().contains(&q))
            .collect()
    }

    pub fn remove_url(&mut self, url: &str) {
        self.entries.retain(|e| e.url != url);
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn incognito_and_disabled_never_record_history() {
        let mut h = HistoryStore::default();
        assert!(!h.record("Secret", "https://example.com", 10, true, true));
        assert!(!h.record("Off", "https://example.com", 10, false, false));
        assert!(!h.record("Internal", "yuukaa://settings", 10, false, true));
        assert!(h.entries.is_empty());
        assert!(h.record("Docs", "https://doc.rust-lang.org/", 20, false, true));
        assert_eq!(h.entries.len(), 1);
    }
}
