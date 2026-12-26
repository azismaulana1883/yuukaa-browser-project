use std::net::Ipv4Addr;

use serde::{Deserialize, Serialize};
use url::Url;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PrivacyPreset {
    #[default]
    Standard,
    Strict,
    Developer,
}

impl PrivacyPreset {
    pub fn label(self) -> &'static str {
        match self {
            Self::Standard => "Standard",
            Self::Strict => "Strict Zero-Trace",
            Self::Developer => "Developer",
        }
    }
}

const EXACT_TRACKING_PARAMS: &[&str] = &[
    "fbclid",
    "gclid",
    "gbraid",
    "wbraid",
    "dclid",
    "msclkid",
    "yclid",
    "twclid",
    "ttclid",
    "mc_eid",
    "mc_cid",
    "igshid",
    "igsh",
    "si",
    "spm",
    "ref_src",
    "ref_url",
    "oly_anon_id",
    "oly_enc_id",
    "_hsenc",
    "_hsmi",
    "mkt_tok",
    "vero_id",
    "wickedid",
    "rb_clickid",
    "s_kwcid",
    "_openstat",
];

const TRACKING_PREFIXES: &[&str] = &["utm_", "pk_", "mtm_", "hsa_", "ga_"];

/// Removes known cross-site tracking query parameters while keeping functional parameters intact.
pub fn strip_tracking_params(raw_url: &str) -> (String, usize) {
    let Ok(mut parsed) = Url::parse(raw_url) else {
        return (raw_url.to_string(), 0);
    };
    if !matches!(parsed.scheme(), "http" | "https") || parsed.query().is_none() {
        return (raw_url.to_string(), 0);
    }

    let mut kept = Vec::new();
    let mut removed = 0usize;
    for (k, v) in parsed.query_pairs() {
        let lower = k.to_ascii_lowercase();
        let is_tracker = EXACT_TRACKING_PARAMS.contains(&lower.as_str())
            || TRACKING_PREFIXES.iter().any(|p| lower.starts_with(p));
        if is_tracker {
            removed += 1;
        } else {
            kept.push((k.into_owned(), v.into_owned()));
        }
    }

    if removed == 0 {
        return (raw_url.to_string(), 0);
    }

    if kept.is_empty() {
        parsed.set_query(None);
    } else {
        let mut ser = url::form_urlencoded::Serializer::new(String::new());
        for (k, v) in kept {
            ser.append_pair(&k, &v);
        }
        let q = ser.finish();
        parsed.set_query(Some(&q));
    }

    (parsed.to_string(), removed)
}

/// Upgrades `http://` URLs to `https://`, skipping local/private LAN addresses.
pub fn maybe_upgrade_https(raw_url: &str, https_only: bool) -> String {
    if !https_only {
        return raw_url.to_string();
    }
    let Ok(mut parsed) = Url::parse(raw_url) else {
        return raw_url.to_string();
    };
    if parsed.scheme() != "http" {
        return raw_url.to_string();
    }
    if let Some(host) = parsed.host_str()
        && is_private_or_local_host(host)
    {
        return raw_url.to_string();
    }
    let _ = parsed.set_scheme("https");
    parsed.to_string()
}

pub fn is_private_or_local_host(host: &str) -> bool {
    let h = host.trim_matches(['[', ']']).to_ascii_lowercase();
    if h == "localhost" || h == "::1" || h.ends_with(".local") || h.ends_with(".localhost") {
        return true;
    }
    if let Ok(ip) = h.parse::<Ipv4Addr>() {
        return ip.is_loopback() || ip.is_private() || ip.is_link_local();
    }
    false
}

/// Headers applied to internal/download HTTP requests to request no tracking.
pub fn privacy_headers(send_gpc_dnt: bool) -> Vec<(&'static str, &'static str)> {
    if send_gpc_dnt {
        vec![("Sec-GPC", "1"), ("DNT", "1")]
    } else {
        Vec::new()
    }
}

/// Forbidden external tracker / telemetry / third-party CDN signatures for source audits.
const FORBIDDEN_SIGNATURES: &[&str] = &[
    "api.bing.com/osjson.aspx",
    "google-analytics.com",
    "googletagmanager.com",
    "doubleclick.net",
    "hotjar.com",
    "mixpanel.com",
    "amplitude.com",
    "sentry.io",
    "fonts.googleapis.com",
    "fonts.gstatic.com",
    "cdn.jsdelivr.net",
    "unpkg.com",
    "cdnjs.cloudflare.com",
    "facebook.net/en_US/fbevents",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditFinding {
    pub signature: String,
    pub line: usize,
}

/// Scans UI or source text to enforce the strict Zero-Tracker / Zero-CDN contract.
pub fn audit_source_for_trackers(source: &str) -> Vec<AuditFinding> {
    let mut findings = Vec::new();
    for (idx, line) in source.lines().enumerate() {
        let lower = line.to_ascii_lowercase();
        for sig in FORBIDDEN_SIGNATURES {
            if lower.contains(&sig.to_ascii_lowercase()) {
                findings.push(AuditFinding {
                    signature: (*sig).to_string(),
                    line: idx + 1,
                });
            }
        }
    }
    findings
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_tracking_params_but_keeps_functional_ones() {
        let input = "https://example.com/watch?v=abc123&utm_source=twitter&utm_campaign=x&fbclid=999&si=zzz&t=42";
        let (clean, count) = strip_tracking_params(input);
        assert_eq!(count, 4);
        assert_eq!(clean, "https://example.com/watch?v=abc123&t=42");
    }

    #[test]
    fn removes_query_entirely_when_only_trackers() {
        let (clean, count) = strip_tracking_params("https://news.example/?gclid=123&utm_medium=email");
        assert_eq!(count, 2);
        assert_eq!(clean, "https://news.example/");
    }

    #[test]
    fn upgrades_public_http_but_never_localhost_or_lan() {
        assert_eq!(maybe_upgrade_https("http://example.com/a", true), "https://example.com/a");
        assert_eq!(maybe_upgrade_https("http://localhost:3000/api", true), "http://localhost:3000/api");
        assert_eq!(maybe_upgrade_https("http://127.0.0.1:8080/", true), "http://127.0.0.1:8080/");
        assert_eq!(maybe_upgrade_https("http://192.168.1.10/", true), "http://192.168.1.10/");
        assert_eq!(maybe_upgrade_https("http://10.0.0.5:9000/", true), "http://10.0.0.5:9000/");
        assert_eq!(maybe_upgrade_https("http://example.com/a", false), "http://example.com/a");
    }

    #[test]
    fn zero_tracker_audit_catches_bing_jsonp_and_analytics() {
        let bad = "<script src=\"https://api.bing.com/osjson.aspx?query=x\"></script>\n<link href=\"https://fonts.googleapis.com/css\">";
        let hits = audit_source_for_trackers(bad);
        assert_eq!(hits.len(), 2);
    }
}
