use std::collections::{HashSet, VecDeque};

use serde::{Deserialize, Serialize};
use url::Url;

const MAX_RECENT_BLOCKS: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockEvent {
    pub domain: String,
    pub url: String,
    pub reason: String,
}

/// Fast domain & subdomain AdBlock / Tracker engine.
///
/// Supports:
/// - hosts format (`0.0.0.0 ads.example.com`, `127.0.0.1 tracker.example.com`)
/// - AdBlock filter syntax (`||ads.example.com^`, exception `@@||safe.example.com^`)
/// - plain domains (`metrics.example.com`)
/// - comments (`#`, `!`)
/// - per-site allowlist overrides
#[derive(Debug, Clone, Default)]
pub struct AdBlockEngine {
    blocked: HashSet<String>,
    exceptions: HashSet<String>,
    site_allowlist: HashSet<String>,
    enabled: bool,
    recent_blocks: VecDeque<BlockEvent>,
    total_blocked: u64,
}

impl AdBlockEngine {
    pub fn new() -> Self {
        Self {
            enabled: true,
            ..Self::default()
        }
    }

    pub fn from_filter_list(text: &str) -> Self {
        let mut engine = Self::new();
        engine.load_filter_list(text);
        engine
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn set_site_allowlist<I, S>(&mut self, domains: I)
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        self.site_allowlist = domains
            .into_iter()
            .filter_map(|d| normalize_host(d.as_ref()))
            .collect();
    }

    pub fn toggle_site_allowlist(&mut self, host: &str) -> bool {
        let Some(norm) = normalize_host(host) else {
            return false;
        };
        if self.site_allowlist.contains(&norm) {
            self.site_allowlist.remove(&norm);
            false
        } else {
            self.site_allowlist.insert(norm);
            true
        }
    }

    pub fn is_site_allowlisted(&self, host: &str) -> bool {
        let Some(norm) = normalize_host(host) else {
            return false;
        };
        matches_domain_or_parent(&self.site_allowlist, &norm)
    }

    pub fn allowlist(&self) -> Vec<String> {
        let mut list: Vec<String> = self.site_allowlist.iter().cloned().collect();
        list.sort();
        list
    }

    pub fn rule_count(&self) -> usize {
        self.blocked.len()
    }

    pub fn total_blocked(&self) -> u64 {
        self.total_blocked
    }

    pub fn recent_blocks(&self) -> Vec<BlockEvent> {
        self.recent_blocks.iter().cloned().collect()
    }

    pub fn clear_stats(&mut self) {
        self.recent_blocks.clear();
        self.total_blocked = 0;
    }

    pub fn load_filter_list(&mut self, text: &str) {
        for raw_line in text.lines() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with('!') || line.starts_with('[') {
                continue;
            }

            if let Some(rest) = line.strip_prefix("@@||") {
                if let Some(host) = extract_adblock_host(rest) {
                    self.exceptions.insert(host);
                }
                continue;
            }

            if let Some(rest) = line.strip_prefix("||") {
                if let Some(host) = extract_adblock_host(rest) {
                    self.blocked.insert(host);
                }
                continue;
            }

            // Hosts file format: "0.0.0.0 domain" or "127.0.0.1 domain"
            let mut parts = line.split_whitespace();
            if let Some(first) = parts.next() {
                if matches!(first, "0.0.0.0" | "127.0.0.1" | "::1") {
                    if let Some(second) = parts.next()
                        && let Some(host) = normalize_host(second)
                        && !matches!(host.as_str(), "localhost" | "localhost.localdomain" | "local" | "broadcasthost" | "0.0.0.0")
                    {
                        self.blocked.insert(host);
                    }
                    continue;
                }

                // Skip cosmetic rules like ##.ad-banner or path-only patterns for domain engine
                if !line.contains("##")
                    && !line.contains("#@#")
                    && !line.contains('/')
                    && !line.contains('*')
                    && let Some(host) = normalize_host(first)
                {
                    self.blocked.insert(host);
                }
            }
        }
    }

    /// Returns `true` if `request_url` should be blocked when navigated from `page_url`.
    pub fn should_block(&self, request_url: &str, page_url: Option<&str>) -> bool {
        self.block_reason(request_url, page_url).is_some()
    }

    pub fn block_reason(&self, request_url: &str, page_url: Option<&str>) -> Option<&'static str> {
        if !self.enabled {
            return None;
        }
        let Ok(req) = Url::parse(request_url) else {
            return None;
        };
        if !matches!(req.scheme(), "http" | "https" | "ws" | "wss") {
            return None;
        }
        let req_host = req.host_str().and_then(normalize_host)?;
        // Never block local development hosts
        if is_local_host(&req_host) {
            return None;
        }

        // Check page-level allowlist
        if let Some(page) = page_url
            && let Ok(page_parsed) = Url::parse(page)
            && let Some(page_host) = page_parsed.host_str().and_then(normalize_host)
            && matches_domain_or_parent(&self.site_allowlist, &page_host)
        {
            return None;
        }

        if matches_domain_or_parent(&self.exceptions, &req_host) {
            return None;
        }

        if matches_domain_or_parent(&self.blocked, &req_host) {
            return Some("filter_list");
        }

        if is_known_telemetry_path(req.path()) {
            return Some("telemetry_path");
        }

        None
    }

    pub fn check_and_record(&mut self, request_url: &str, page_url: Option<&str>) -> Option<BlockEvent> {
        let reason = self.block_reason(request_url, page_url)?;
        let domain = Url::parse(request_url)
            .ok()
            .and_then(|u| u.host_str().map(str::to_string))
            .unwrap_or_else(|| request_url.to_string());
        let evt = BlockEvent {
            domain,
            url: request_url.to_string(),
            reason: reason.to_string(),
        };
        self.total_blocked += 1;
        if self.recent_blocks.len() >= MAX_RECENT_BLOCKS {
            self.recent_blocks.pop_front();
        }
        self.recent_blocks.push_back(evt.clone());
        Some(evt)
    }
}

pub fn normalize_host(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_end_matches('.').to_ascii_lowercase();
    if trimmed.is_empty() || trimmed.len() > 253 {
        return None;
    }
    if trimmed.contains(' ') || !trimmed.contains('.') {
        return None;
    }
    if trimmed
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
    {
        Some(trimmed)
    } else {
        None
    }
}

fn extract_adblock_host(rest: &str) -> Option<String> {
    let end = rest
        .find(['^', '/', '$', '?', ':'])
        .unwrap_or(rest.len());
    normalize_host(&rest[..end])
}

fn matches_domain_or_parent(set: &HashSet<String>, host: &str) -> bool {
    if set.contains(host) {
        return true;
    }
    let mut remainder = host;
    while let Some(pos) = remainder.find('.') {
        remainder = &remainder[pos + 1..];
        if !remainder.contains('.') {
            break;
        }
        if set.contains(remainder) {
            return true;
        }
    }
    false
}

fn is_local_host(host: &str) -> bool {
    matches!(host, "localhost" | "127.0.0.1" | "::1") || host.ends_with(".local")
}

fn is_known_telemetry_path(path: &str) -> bool {
    let p = path.to_ascii_lowercase();
    p == "/collect"
        || p == "/g/collect"
        || p.ends_with("/pagead/js/adsbygoogle.js")
        || p.ends_with("/gtag/js")
        || p.ends_with("/analytics.js")
        || p.ends_with("/fbevents.js")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_bundled_89k_adblock_list() {
        let engine = crate::bundled_adblock();
        assert!(engine.rule_count() > 50_000, "expected >50k domains, got {}", engine.rule_count());
    }

    #[test]
    fn blocks_exact_and_subdomains_respecting_exceptions_and_allowlist() {
        let list = "
# comment
0.0.0.0 ads.example.com
127.0.0.1 tracker.net
||analytics.foo.org^
@@||safe.tracker.net^
";
        let mut engine = AdBlockEngine::from_filter_list(list);
        assert!(engine.should_block("https://ads.example.com/banner.js", None));
        assert!(engine.should_block("https://sub.ads.example.com/pixel.gif", None));
        assert!(engine.should_block("https://pixel.tracker.net/p", None));
        assert!(!engine.should_block("https://safe.tracker.net/ok", None));
        assert!(engine.should_block("https://a.analytics.foo.org/v1", None));
        assert!(!engine.should_block("http://localhost:3000/analytics.js", None));

        engine.toggle_site_allowlist("trusted.site");
        assert!(!engine.should_block("https://ads.example.com/x", Some("https://trusted.site/page")));
    }

    #[test]
    fn records_recent_blocks_bounded() {
        let mut engine = AdBlockEngine::from_filter_list("0.0.0.0 ads.test");
        for i in 0..250 {
            engine.check_and_record(&format!("https://ads.test/{i}"), None);
        }
        assert_eq!(engine.total_blocked(), 250);
        assert_eq!(engine.recent_blocks().len(), MAX_RECENT_BLOCKS);
    }
}
