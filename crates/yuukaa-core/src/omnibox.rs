use std::net::IpAddr;
use std::time::Duration;

use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use serde::{Deserialize, Serialize};

use crate::bookmarks::Bookmark;
use crate::config::ShortcutItem;
use crate::history::HistoryEntry;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SearchEngine {
    #[default]
    #[serde(rename = "google_co_id")]
    GoogleCoId,
    Google,
    DuckDuckGo,
    Bing,
    Brave,
    Startpage,
    Yahoo,
    Ecosia,
}

impl SearchEngine {
    pub fn from_id(id: &str) -> Self {
        match id.trim().to_ascii_lowercase().as_str() {
            "google_co_id" | "google.co.id" | "google_id" => Self::GoogleCoId,
            "google" | "google.com" => Self::Google,
            "duckduckgo" | "ddg" => Self::DuckDuckGo,
            "bing" => Self::Bing,
            "brave" => Self::Brave,
            "startpage" => Self::Startpage,
            "yahoo" => Self::Yahoo,
            "ecosia" => Self::Ecosia,
            _ => Self::GoogleCoId,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::GoogleCoId => "google_co_id",
            Self::Google => "google",
            Self::DuckDuckGo => "duckduckgo",
            Self::Bing => "bing",
            Self::Brave => "brave",
            Self::Startpage => "startpage",
            Self::Yahoo => "yahoo",
            Self::Ecosia => "ecosia",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::GoogleCoId => "Google Indonesia (google.co.id)",
            Self::Google => "Google (google.com)",
            Self::DuckDuckGo => "DuckDuckGo (Private)",
            Self::Bing => "Bing",
            Self::Brave => "Brave Search",
            Self::Startpage => "Startpage",
            Self::Yahoo => "Yahoo",
            Self::Ecosia => "Ecosia",
        }
    }

    pub fn search_url(self, query: &str) -> String {
        let encoded = utf8_percent_encode(query.trim(), NON_ALPHANUMERIC).to_string();
        match self {
            Self::GoogleCoId => format!("https://www.google.co.id/search?q={encoded}"),
            Self::Google => format!("https://www.google.com/search?q={encoded}"),
            Self::DuckDuckGo => format!("https://duckduckgo.com/?q={encoded}"),
            Self::Bing => format!("https://www.bing.com/search?q={encoded}"),
            Self::Brave => format!("https://search.brave.com/search?q={encoded}"),
            Self::Startpage => format!("https://www.startpage.com/sp/search?query={encoded}"),
            Self::Yahoo => format!("https://search.yahoo.com/search?p={encoded}"),
            Self::Ecosia => format!("https://www.ecosia.org/search?q={encoded}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum NavigationTarget {
    Internal(String),
    Url(String),
    Search(String),
}

impl NavigationTarget {
    pub fn as_url_str(&self) -> &str {
        match self {
            Self::Internal(s) | Self::Url(s) | Self::Search(s) => s,
        }
    }
}

pub fn resolve_input(input: &str, engine: SearchEngine, https_only: bool) -> NavigationTarget {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return NavigationTarget::Internal("yuukaa://home".to_string());
    }

    if trimmed.starts_with("yuukaa://") {
        return NavigationTarget::Internal(trimmed.to_string());
    }

    if trimmed == "about:blank" {
        return NavigationTarget::Internal("about:blank".to_string());
    }

    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        let upgraded = crate::privacy::maybe_upgrade_https(trimmed, https_only);
        return NavigationTarget::Url(upgraded);
    }

    // Localhost, loopback IPv4/IPv6 with optional port & path
    let host_part = trimmed.split('/').next().unwrap_or(trimmed);
    let host_no_port = if host_part.starts_with('[') {
        host_part.split(']').next().unwrap_or(host_part).trim_start_matches('[')
    } else {
        host_part.split(':').next().unwrap_or(host_part)
    };

    if !trimmed.contains(' ')
        && (host_no_port.eq_ignore_ascii_case("localhost")
            || host_no_port.parse::<IpAddr>().is_ok())
    {
        return NavigationTarget::Url(format!("http://{trimmed}"));
    }

    // Looks like a domain (e.g. github.com, docs.rs/serde)
    if !trimmed.contains(' ') && host_no_port.contains('.') && !trimmed.starts_with('.') {
        let scheme = if crate::privacy::is_private_or_local_host(host_no_port) {
            "http"
        } else {
            "https"
        };
        return NavigationTarget::Url(format!("{scheme}://{trimmed}"));
    }

    NavigationTarget::Search(engine.search_url(trimmed))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SuggestionItem {
    pub kind: String, // "bookmark" | "history" | "internal" | "search"
    pub title: String,
    pub value: String,
}

const INTERNAL_PAGES: &[(&str, &str)] = &[
    ("Home", "yuukaa://home"),
    ("Settings", "yuukaa://settings"),
    ("Bookmarks", "yuukaa://bookmarks"),
    ("History", "yuukaa://history"),
    ("Downloads", "yuukaa://downloads"),
    ("Incognito Tab", "yuukaa://incognito"),
];

/// Small curated offline hints (0 network calls, 0 tracking) so typing e.g. `you`
/// immediately suggests YouTube even on a fresh profile.
const OFFLINE_TOP_SITES: &[(&str, &str)] = &[
    ("YouTube", "https://www.youtube.com/"),
    ("GitHub", "https://github.com/"),
    ("Google Indonesia", "https://www.google.co.id/"),
    ("Google", "https://www.google.com/"),
    ("DuckDuckGo", "https://duckduckgo.com/"),
    ("Bing", "https://www.bing.com/"),
    ("Wikipedia", "https://www.wikipedia.org/"),
    ("Reddit", "https://www.reddit.com/"),
    ("Stack Overflow", "https://stackoverflow.com/"),
    ("MDN Web Docs", "https://developer.mozilla.org/"),
    ("Rust Docs", "https://doc.rust-lang.org/"),
    ("Gmail", "https://mail.google.com/"),
    ("Google Drive", "https://drive.google.com/"),
    ("X (Twitter)", "https://x.com/"),
    ("Instagram", "https://www.instagram.com/"),
    ("WhatsApp Web", "https://web.whatsapp.com/"),
    ("Netflix", "https://www.netflix.com/"),
    ("Spotify Web", "https://open.spotify.com/"),
    ("ChatGPT", "https://chatgpt.com/"),
];

fn clean_host_for_match(url: &str) -> String {
    url.trim()
        .strip_prefix("https://")
        .or_else(|| url.trim().strip_prefix("http://"))
        .unwrap_or(url.trim())
        .strip_prefix("www.")
        .unwrap_or_else(|| {
            url.trim()
                .strip_prefix("https://")
                .or_else(|| url.trim().strip_prefix("http://"))
                .unwrap_or(url.trim())
        })
        .trim_end_matches('/')
        .to_ascii_lowercase()
}

/// Computes inline autocomplete remainder (e.g. `"you"` -> `"youtube.com"`).
pub fn inline_completion(
    query: &str,
    shortcuts: &[ShortcutItem],
    bookmarks: &[Bookmark],
    history: &[HistoryEntry],
) -> Option<String> {
    let q = query.trim().to_ascii_lowercase();
    if q.len() < 2 || q.contains(' ') || q.starts_with("http") || q.starts_with("yuukaa://") {
        return None;
    }
    let candidates = bookmarks
        .iter()
        .map(|b| b.url.as_str())
        .chain(shortcuts.iter().map(|s| s.url.as_str()))
        .chain(history.iter().map(|h| h.url.as_str()))
        .chain(OFFLINE_TOP_SITES.iter().map(|(_, u)| *u));

    for raw in candidates {
        let host = clean_host_for_match(raw);
        let host_only = host.split('/').next().unwrap_or(&host);
        if host_only.starts_with(&q) && host_only.len() > q.len() {
            return Some(format!("{}{}", query.trim(), &host_only[q.len()..]));
        }
    }
    None
}

/// Offline-first suggestion ranking: never sends network requests.
/// Ranks prefix matches first across Shortcuts, Bookmarks, History, Internal pages, and
/// offline popular sites, always ending with a direct Search fallback row.
pub fn offline_suggestions(
    query: &str,
    bookmarks: &[Bookmark],
    history: &[HistoryEntry],
    limit: usize,
) -> Vec<SuggestionItem> {
    offline_suggestions_with_shortcuts(query, &[], bookmarks, history, SearchEngine::DuckDuckGo, limit)
}

pub fn offline_suggestions_with_shortcuts(
    query: &str,
    shortcuts: &[ShortcutItem],
    bookmarks: &[Bookmark],
    history: &[HistoryEntry],
    engine: SearchEngine,
    limit: usize,
) -> Vec<SuggestionItem> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() || limit == 0 {
        return Vec::new();
    }

    let mut scored: Vec<(u8, SuggestionItem)> = Vec::new();
    let mut push = |priority: u8, kind: &str, title: &str, value: &str| {
        if !scored.iter().any(|(_, it)| it.value.eq_ignore_ascii_case(value)) {
            scored.push((
                priority,
                SuggestionItem {
                    kind: kind.to_string(),
                    title: title.to_string(),
                    value: value.to_string(),
                },
            ));
        }
    };

    for bm in bookmarks {
        let tl = bm.title.to_ascii_lowercase();
        let hl = clean_host_for_match(&bm.url);
        if tl.starts_with(&q) || hl.starts_with(&q) {
            push(0, "bookmark", &bm.title, &bm.url);
        } else if tl.contains(&q) || bm.url.to_ascii_lowercase().contains(&q) {
            push(3, "bookmark", &bm.title, &bm.url);
        }
    }

    for sc in shortcuts {
        let tl = sc.title.to_ascii_lowercase();
        let hl = clean_host_for_match(&sc.url);
        if tl.starts_with(&q) || hl.starts_with(&q) {
            push(1, "shortcut", &sc.title, &sc.url);
        } else if tl.contains(&q) || sc.url.to_ascii_lowercase().contains(&q) {
            push(4, "shortcut", &sc.title, &sc.url);
        }
    }

    for h in history {
        let tl = h.title.to_ascii_lowercase();
        let hl = clean_host_for_match(&h.url);
        if tl.starts_with(&q) || hl.starts_with(&q) {
            push(2, "history", &h.title, &h.url);
        } else if tl.contains(&q) || h.url.to_ascii_lowercase().contains(&q) {
            push(5, "history", &h.title, &h.url);
        }
    }

    for (title, route) in INTERNAL_PAGES {
        if title.to_ascii_lowercase().starts_with(&q) || route.contains(&q) {
            push(6, "page", title, route);
        }
    }

    for (title, url) in OFFLINE_TOP_SITES {
        let tl = title.to_ascii_lowercase();
        let hl = clean_host_for_match(url);
        if tl.starts_with(&q) || hl.starts_with(&q) {
            push(2, "site", title, url);
        } else if tl.contains(&q) || hl.contains(&q) {
            push(7, "site", title, url);
        }
    }

    scored.sort_by_key(|(p, _)| *p);
    let mut out: Vec<SuggestionItem> = scored
        .into_iter()
        .take(limit.saturating_sub(1).max(1))
        .map(|(_, item)| item)
        .collect();

    if out.len() < limit {
        out.push(SuggestionItem {
            kind: "search".to_string(),
            title: format!("Cari \"{}\" di {}", query.trim(), engine.label()),
            value: query.trim().to_string(),
        });
    }
    out
}

/// Strictly opt-in DuckDuckGo autocomplete fetcher. Only call when `online_suggest_opt_in == true`.
pub fn fetch_duckduckgo_suggestions_opt_in(query: &str, enabled: bool) -> Vec<SuggestionItem> {
    if !enabled {
        return Vec::new();
    }
    let trimmed = query.trim();
    if trimmed.len() < 2 {
        return Vec::new();
    }
    let encoded = utf8_percent_encode(trimmed, NON_ALPHANUMERIC).to_string();
    let url = format!("https://duckduckgo.com/ac/?q={encoded}&type=list");

    let config = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(2)))
        .build();
    let agent: ureq::Agent = config.into();
    let Ok(mut resp) = agent
        .get(&url)
        .header("User-Agent", crate::USER_AGENT_PRODUCT)
        .call()
    else {
        return Vec::new();
    };
    let Ok(body) = resp.body_mut().read_to_string() else {
        return Vec::new();
    };
    let Ok(json) = serde_json::from_str::<serde_json::Value>(&body) else {
        return Vec::new();
    };
    json.get(1)
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str())
                .take(6)
                .map(|s| SuggestionItem {
                    kind: "search".to_string(),
                    title: s.to_string(),
                    value: s.to_string(),
                })
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_localhost_ips_domains_internal_and_queries() {
        assert_eq!(
            resolve_input("localhost:3000", SearchEngine::DuckDuckGo, true),
            NavigationTarget::Url("http://localhost:3000".to_string())
        );
        assert_eq!(
            resolve_input("127.0.0.1:8080/api", SearchEngine::DuckDuckGo, true),
            NavigationTarget::Url("http://127.0.0.1:8080/api".to_string())
        );
        assert_eq!(
            resolve_input("github.com/rust-lang", SearchEngine::DuckDuckGo, true),
            NavigationTarget::Url("https://github.com/rust-lang".to_string())
        );
        assert_eq!(
            resolve_input("yuukaa://settings", SearchEngine::DuckDuckGo, true),
            NavigationTarget::Internal("yuukaa://settings".to_string())
        );
        assert!(matches!(
            resolve_input("how to write rust", SearchEngine::DuckDuckGo, true),
            NavigationTarget::Search(u) if u.starts_with("https://duckduckgo.com/?q=")
        ));
        assert_eq!(SearchEngine::default(), SearchEngine::GoogleCoId);
        assert_eq!(SearchEngine::from_id("google.co.id"), SearchEngine::GoogleCoId);
        assert!(matches!(
            resolve_input("berita hari ini", SearchEngine::default(), true),
            NavigationTarget::Search(u) if u.starts_with("https://www.google.co.id/search?q=")
        ));
        assert!(SearchEngine::Bing.search_url("test").starts_with("https://www.bing.com/search?q="));
        assert!(SearchEngine::Yahoo.search_url("test").starts_with("https://search.yahoo.com/search?p="));
        assert!(SearchEngine::Ecosia.search_url("test").starts_with("https://www.ecosia.org/search?q="));
    }

    #[test]
    fn offline_suggestions_rank_bookmarks_then_history_then_internal() {
        let bms = vec![Bookmark::new("Rust Lang", "https://rust-lang.org", "Dev")];
        let hist = vec![HistoryEntry {
            title: "Rust Book".to_string(),
            url: "https://doc.rust-lang.org/book/".to_string(),
            visited_at: 100,
        }];
        let items = offline_suggestions("rust", &bms, &hist, 5);
        assert!(items.len() >= 2);
        assert_eq!(items[0].kind, "bookmark");
        assert_eq!(items[1].kind, "history");
    }

    #[test]
    fn typing_you_suggests_youtube_first_and_inline_completes() {
        let shortcuts = vec![ShortcutItem {
            title: "YouTube".to_string(),
            url: "https://www.youtube.com/".to_string(),
            pinned: true,
        }];
        let items = offline_suggestions_with_shortcuts("you", &shortcuts, &[], &[], SearchEngine::DuckDuckGo, 6);
        assert_eq!(items[0].title, "YouTube");
        assert_eq!(items[0].value, "https://www.youtube.com/");
        assert!(items.iter().any(|i| i.kind == "search"));
        assert_eq!(
            inline_completion("you", &shortcuts, &[], &[]),
            Some("youtube.com".to_string())
        );

        // Even with zero shortcuts/bookmarks/history, offline hints still suggest YouTube!
        let fresh = offline_suggestions_with_shortcuts("you", &[], &[], &[], SearchEngine::DuckDuckGo, 6);
        assert_eq!(fresh[0].title, "YouTube");

        // Progressive typing sequence y -> yo -> you must keep YouTube ranked #1.
        for typed in ["y", "yo", "you"] {
            let step = offline_suggestions_with_shortcuts(typed, &shortcuts, &[], &[], SearchEngine::DuckDuckGo, 6);
            assert_eq!(step[0].title, "YouTube", "failed for typed={typed}");
        }
        assert_eq!(inline_completion("y", &shortcuts, &[], &[]), None); // Wait until >=2 chars
        assert_eq!(inline_completion("yo", &shortcuts, &[], &[]), Some("youtube.com".to_string()));
        assert_eq!(inline_completion("you", &shortcuts, &[], &[]), Some("youtube.com".to_string()));
    }

    #[test]
    fn opt_in_suggest_returns_empty_when_disabled() {
        assert!(fetch_duckduckgo_suggestions_opt_in("rust", false).is_empty());
    }
}
