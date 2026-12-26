use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use url::Url;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum DnsProvider {
    System,
    Cloudflare,
    Quad9,
    #[default]
    AdGuard,
    Google,
    Custom,
}

impl DnsProvider {
    pub fn from_id(id: &str) -> Self {
        match id.trim().to_ascii_lowercase().as_str() {
            "none" | "system" | "off" => Self::System,
            "cloudflare" => Self::Cloudflare,
            "quad9" => Self::Quad9,
            "adguard" => Self::AdGuard,
            "google" => Self::Google,
            "custom" => Self::Custom,
            _ => Self::System,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Cloudflare => "cloudflare",
            Self::Quad9 => "quad9",
            Self::AdGuard => "adguard",
            Self::Google => "google",
            Self::Custom => "custom",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::System => "System Default",
            Self::Cloudflare => "Cloudflare (1.1.1.1)",
            Self::Quad9 => "Quad9 (Security)",
            Self::AdGuard => "AdGuard DNS (Ads & Trackers)",
            Self::Google => "Google Public DNS",
            Self::Custom => "Custom DoH",
        }
    }

    pub fn doh_template(self, custom_url: &str) -> Option<String> {
        match self {
            Self::System => None,
            Self::Cloudflare => Some("https://cloudflare-dns.com/dns-query".to_string()),
            Self::Quad9 => Some("https://dns.quad9.net/dns-query".to_string()),
            Self::AdGuard => Some("https://dns.adguard-dns.com/dns-query".to_string()),
            Self::Google => Some("https://dns.google/dns-query".to_string()),
            Self::Custom => validate_doh_url(custom_url).ok(),
        }
    }
}

pub fn validate_doh_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("URL DoH tidak boleh kosong.".to_string());
    }
    if trimmed.chars().any(char::is_whitespace) {
        return Err("URL DoH tidak boleh mengandung spasi.".to_string());
    }
    let parsed = Url::parse(trimmed).map_err(|e| format!("URL DoH tidak valid: {e}"))?;
    if parsed.scheme() != "https" {
        return Err("DoH wajib menggunakan HTTPS (https://...).".to_string());
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("URL DoH tidak boleh menyertakan kredensial.".to_string());
    }
    if parsed.host_str().is_none() {
        return Err("URL DoH harus memiliki nama host yang valid.".to_string());
    }
    Ok(trimmed.to_string())
}

/// Builds Chromium/WebView2 CLI arguments so DNS over HTTPS is *actually* enforced.
/// Fixes the legacy Python v14 bug where DNS config was stored but never applied.
pub fn build_webview2_args(
    provider: DnsProvider,
    custom_url: &str,
    send_gpc_dnt: bool,
    hardware_accel: bool,
) -> Vec<String> {
    let mut args = vec![
        "--disable-background-networking".to_string(),
        "--disable-breakpad".to_string(),
        "--disable-domain-reliability".to_string(),
        "--disable-sync".to_string(),
        // Keep component registration active so WebView2 loads bundled WidevineCdm (DRM/Netflix).
        "--disable-default-apps".to_string(),
        "--disable-features=OptimizationHints,MediaRouter,Translate".to_string(),
        "--no-pings".to_string(),
    ];

    let mut enabled_features: Vec<&str> = Vec::new();
    if let Some(template) = provider.doh_template(custom_url) {
        enabled_features.push("DnsOverHttps");
        args.push("--dns-over-https-mode=secure".to_string());
        args.push(format!("--dns-over-https-templates={template}"));
    }

    if send_gpc_dnt {
        enabled_features.push("GlobalPrivacyControl");
    }

    if !enabled_features.is_empty() {
        // Chromium overwrites repeated --enable-features flags, so join them once.
        args.push(format!("--enable-features={}", enabled_features.join(",")));
    }

    if !hardware_accel {
        args.push("--disable-gpu".to_string());
        args.push("--disable-gpu-compositing".to_string());
    }

    args
}

/// Builds a minimal RFC 1035 DNS wire query (type A) for testing a DoH endpoint.
pub fn build_dns_query_packet(domain: &str, tx_id: u16) -> Result<Vec<u8>, String> {
    let clean = domain.trim().trim_end_matches('.');
    if clean.is_empty() {
        return Err("domain kosong".to_string());
    }
    let mut pkt = Vec::with_capacity(64);
    pkt.extend_from_slice(&tx_id.to_be_bytes());
    pkt.extend_from_slice(&[0x01, 0x00]); // RD = 1
    pkt.extend_from_slice(&[0x00, 0x01]); // QDCOUNT = 1
    pkt.extend_from_slice(&[0x00, 0x00]); // ANCOUNT
    pkt.extend_from_slice(&[0x00, 0x00]); // NSCOUNT
    pkt.extend_from_slice(&[0x00, 0x00]); // ARCOUNT
    for label in clean.split('.') {
        if label.is_empty() || label.len() > 63 {
            return Err("label domain tidak valid".to_string());
        }
        pkt.push(label.len() as u8);
        pkt.extend_from_slice(label.as_bytes());
    }
    pkt.push(0x00);
    pkt.extend_from_slice(&[0x00, 0x01]); // QTYPE = A
    pkt.extend_from_slice(&[0x00, 0x01]); // QCLASS = IN
    Ok(pkt)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DnsTestResult {
    pub provider: String,
    pub endpoint: String,
    pub ok: bool,
    pub latency_ms: u64,
    pub message: String,
}

/// Performs an on-demand DoH latency check using `ureq` + `rustls` (zero background polling).
pub fn test_doh_endpoint(provider: DnsProvider, custom_url: &str) -> DnsTestResult {
    let Some(endpoint) = provider.doh_template(custom_url) else {
        return DnsTestResult {
            provider: provider.label().to_string(),
            endpoint: "System Resolver".to_string(),
            ok: true,
            latency_ms: 0,
            message: "Menggunakan DNS bawaan sistem operasi.".to_string(),
        };
    };

    let packet = match build_dns_query_packet("example.com", 0x5955) {
        Ok(p) => p,
        Err(e) => {
            return DnsTestResult {
                provider: provider.label().to_string(),
                endpoint,
                ok: false,
                latency_ms: 0,
                message: e,
            };
        }
    };

    let start = Instant::now();
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(5)))
        .build();
    let agent: ureq::Agent = config.into();
    let resp = agent
        .post(&endpoint)
        .header("Accept", "application/dns-message")
        .header("Content-Type", "application/dns-message")
        .send(&packet[..]);
    let elapsed = start.elapsed().as_millis() as u64;

    match resp {
        Ok(r) if r.status().as_u16() == 200 => DnsTestResult {
            provider: provider.label().to_string(),
            endpoint,
            ok: true,
            latency_ms: elapsed,
            message: format!("DoH responsif ({elapsed} ms)."),
        },
        Ok(r) => DnsTestResult {
            provider: provider.label().to_string(),
            endpoint,
            ok: false,
            latency_ms: elapsed,
            message: format!("Server DoH mengembalikan HTTP {}.", r.status().as_u16()),
        },
        Err(e) => DnsTestResult {
            provider: provider.label().to_string(),
            endpoint,
            ok: false,
            latency_ms: elapsed,
            message: format!("Gagal menghubungi DoH: {e}"),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_doh_urls_strictly() {
        assert!(validate_doh_url("https://dns.adguard-dns.com/dns-query").is_ok());
        assert!(validate_doh_url("http://dns.adguard-dns.com/dns-query").is_err());
        assert!(validate_doh_url("https://user:pass@dns.example/dns-query").is_err());
        assert!(validate_doh_url("not a url").is_err());
    }

    #[test]
    fn builds_real_webview2_doh_and_privacy_flags() {
        let args = build_webview2_args(DnsProvider::AdGuard, "", true, false);
        assert!(args.iter().any(|a| a == "--dns-over-https-mode=secure"));
        assert!(args.iter().any(|a| a.starts_with("--dns-over-https-templates=https://dns.adguard-dns.com/dns-query")));
        assert!(args.iter().any(|a| a == "--disable-background-networking"));
        assert!(!args.iter().any(|a| a == "--disable-component-update"));
        assert!(args.iter().any(|a| a == "--no-pings"));
        assert!(args.iter().any(|a| a == "--disable-gpu"));
        assert_eq!(args.iter().filter(|a| a.starts_with("--enable-features=")).count(), 1);
        assert!(args.iter().any(|a| a == "--enable-features=DnsOverHttps,GlobalPrivacyControl"));

        let sys_args = build_webview2_args(DnsProvider::System, "", false, true);
        assert!(!sys_args.iter().any(|a| a.contains("dns-over-https")));
        assert!(!sys_args.iter().any(|a| a == "--disable-gpu"));
    }

    #[test]
    fn builds_valid_rfc1035_wire_query() {
        let pkt = build_dns_query_packet("example.com", 0x1234).unwrap();
        assert_eq!(&pkt[0..2], &[0x12, 0x34]);
        assert_eq!(&pkt[4..6], &[0x00, 0x01]);
        assert_eq!(pkt[12], 7);
        assert_eq!(&pkt[13..20], b"example");
        assert_eq!(pkt[20], 3);
        assert_eq!(&pkt[21..24], b"com");
        assert_eq!(pkt[24], 0);
    }
}
