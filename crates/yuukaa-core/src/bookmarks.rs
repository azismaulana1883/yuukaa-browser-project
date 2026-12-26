use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::config::atomic_write;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bookmark {
    pub title: String,
    pub url: String,
    #[serde(default = "default_folder")]
    pub folder: String,
}

fn default_folder() -> String {
    "All Bookmarks".to_string()
}

impl Bookmark {
    pub fn new(title: impl Into<String>, url: impl Into<String>, folder: impl Into<String>) -> Self {
        let folder_s = folder.into();
        Self {
            title: title.into(),
            url: url.into(),
            folder: if folder_s.trim().is_empty() {
                default_folder()
            } else {
                folder_s
            },
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BookmarkStore {
    pub items: Vec<Bookmark>,
}

impl BookmarkStore {
    pub fn load_or_default(path: &Path) -> Self {
        let Ok(raw) = fs::read_to_string(path) else {
            return Self::default();
        };
        Self::parse_json(&raw)
    }

    /// Parses both new format and legacy Python v14 array format `[ {title, url, folder} ]`.
    pub fn parse_json(raw: &str) -> Self {
        if let Ok(items) = serde_json::from_str::<Vec<Bookmark>>(raw) {
            return Self { items };
        }
        serde_json::from_str::<BookmarkStore>(raw).unwrap_or_default()
    }

    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent).map_err(|e| format!("create bookmarks dir: {e}"))?;
        }
        let json = serde_json::to_string_pretty(&self.items).map_err(|e| e.to_string())?;
        atomic_write(path, json.as_bytes())
    }

    pub fn is_bookmarked(&self, url: &str) -> bool {
        self.items.iter().any(|b| b.url == url)
    }

    pub fn upsert(&mut self, bookmark: Bookmark) -> bool {
        if let Some(existing) = self.items.iter_mut().find(|b| b.url == bookmark.url) {
            existing.title = bookmark.title;
            existing.folder = bookmark.folder;
            false
        } else {
            self.items.push(bookmark);
            true
        }
    }

    pub fn remove_by_url(&mut self, url: &str) -> bool {
        let before = self.items.len();
        self.items.retain(|b| b.url != url);
        self.items.len() != before
    }

    pub fn folders(&self) -> Vec<String> {
        let mut set = BTreeSet::new();
        set.insert(default_folder());
        for b in &self.items {
            if !b.folder.trim().is_empty() {
                set.insert(b.folder.clone());
            }
        }
        set.into_iter().collect()
    }

    pub fn export_netscape_html(&self) -> String {
        let mut out = String::from(
            "<!DOCTYPE NETSCAPE-Bookmark-file-1>\n<META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">\n<TITLE>Yuukaa Bookmarks</TITLE>\n<H1>Bookmarks</H1>\n<DL><p>\n",
        );
        for folder in self.folders() {
            let entries: Vec<&Bookmark> = self.items.iter().filter(|b| b.folder == folder).collect();
            if entries.is_empty() {
                continue;
            }
            out.push_str(&format!("    <DT><H3>{}</H3>\n    <DL><p>\n", html_escape(&folder)));
            for b in entries {
                out.push_str(&format!(
                    "        <DT><A HREF=\"{}\">{}</A>\n",
                    html_escape(&b.url),
                    html_escape(&b.title)
                ));
            }
            out.push_str("    </DL><p>\n");
        }
        out.push_str("</DL><p>\n");
        out
    }

    pub fn deduplicate(&mut self) -> usize {
        let mut seen = BTreeSet::new();
        let before = self.items.len();
        self.items.retain(|b| seen.insert(b.url.clone()));
        before - self.items.len()
    }
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_legacy_python_bookmarks_array() {
        let raw = r#"[{"title":"YouTube","url":"https://www.youtube.com/","folder":"All Bookmarks"}]"#;
        let store = BookmarkStore::parse_json(raw);
        assert_eq!(store.items.len(), 1);
        assert!(store.is_bookmarked("https://www.youtube.com/"));
    }

    #[test]
    fn upsert_dedupe_remove_and_export_html() {
        let mut store = BookmarkStore::default();
        assert!(store.upsert(Bookmark::new("GitHub", "https://github.com/", "Dev")));
        assert!(!store.upsert(Bookmark::new("GitHub HQ", "https://github.com/", "Dev")));
        store.items.push(Bookmark::new("Dup", "https://github.com/", "Dev"));
        assert_eq!(store.deduplicate(), 1);
        let html = store.export_netscape_html();
        assert!(html.contains("GitHub HQ"));
        assert!(store.remove_by_url("https://github.com/"));
        assert!(store.items.is_empty());
    }
}
