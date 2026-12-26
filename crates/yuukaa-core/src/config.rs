use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::dns::DnsProvider;
use crate::omnibox::SearchEngine;
use crate::privacy::PrivacyPreset;
use crate::theme::{AccentPreset, ThemeMode};

pub const CURRENT_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum DesktopLayout {
    #[default]
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ConsoleDock {
    #[default]
    Bottom,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum UiDensity {
    Compact,
    #[default]
    Comfort,
    Spacious,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum HomeMode {
    Zen,
    #[default]
    Bento,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AndroidBarPosition {
    #[default]
    Bottom,
    Top,
    AutoHide,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShortcutItem {
    pub title: String,
    pub url: String,
    #[serde(default)]
    pub pinned: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BentoWidgets {
    #[serde(default = "yes")]
    pub shortcuts: bool,
    #[serde(default = "yes")]
    pub shield_pulse: bool,
    #[serde(default = "yes")]
    pub scratchpad: bool,
    #[serde(default = "yes")]
    pub system_pulse: bool,
    #[serde(default = "yes")]
    pub recent_tabs: bool,
}

impl Default for BentoWidgets {
    fn default() -> Self {
        Self {
            shortcuts: true,
            shield_pulse: true,
            scratchpad: true,
            system_pulse: true,
            recent_tabs: true,
        }
    }
}

fn yes() -> bool {
    true
}

fn default_schema() -> u32 {
    CURRENT_SCHEMA_VERSION
}

fn default_sleep_timeout() -> u64 {
    300
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct YuukaaConfig {
    #[serde(default = "default_schema")]
    pub schema_version: u32,
    pub theme: ThemeMode,
    pub accent: AccentPreset,
    pub custom_accent: Option<String>,
    pub adaptive_accent_from_bg: bool,
    pub bg_image: String,
    pub layout: DesktopLayout,
    pub console_dock: ConsoleDock,
    pub density: UiDensity,
    pub eco_mode: bool,
    pub home_mode: HomeMode,
    pub search_engine: SearchEngine,
    /// Strictly opt-in: false by default so keystrokes never leave the device.
    pub online_suggest_opt_in: bool,
    pub dns_provider: DnsProvider,
    pub custom_dns_url: String,
    pub privacy_preset: PrivacyPreset,
    pub adblock_enabled: bool,
    pub cosmetic_filter: bool,
    pub strip_tracking_params: bool,
    pub https_only: bool,
    pub anti_fingerprint: bool,
    pub send_gpc_dnt: bool,
    pub save_history: bool,
    #[serde(default = "default_sleep_timeout")]
    pub sleep_timeout_secs: u64,
    pub download_path: String,
    pub hardware_accel: bool,
    pub android_bar_position: AndroidBarPosition,
    pub bento_widgets: BentoWidgets,
    pub shortcuts: Vec<ShortcutItem>,
    pub scratchpad: String,
    pub adblock_allowlist: Vec<String>,
}

impl Default for YuukaaConfig {
    fn default() -> Self {
        Self {
            schema_version: CURRENT_SCHEMA_VERSION,
            theme: ThemeMode::System,
            accent: AccentPreset::Coral,
            custom_accent: None,
            adaptive_accent_from_bg: false,
            bg_image: String::new(),
            layout: DesktopLayout::Horizontal,
            console_dock: ConsoleDock::Bottom,
            density: UiDensity::Comfort,
            eco_mode: false,
            home_mode: HomeMode::Bento,
            search_engine: SearchEngine::DuckDuckGo,
            online_suggest_opt_in: false,
            dns_provider: DnsProvider::AdGuard,
            custom_dns_url: String::new(),
            privacy_preset: PrivacyPreset::Standard,
            adblock_enabled: true,
            cosmetic_filter: true,
            strip_tracking_params: true,
            https_only: true,
            anti_fingerprint: true,
            send_gpc_dnt: true,
            save_history: true,
            sleep_timeout_secs: 300,
            download_path: default_download_dir(),
            hardware_accel: true,
            android_bar_position: AndroidBarPosition::Bottom,
            bento_widgets: BentoWidgets::default(),
            shortcuts: vec![
                ShortcutItem {
                    title: "GitHub".to_string(),
                    url: "https://github.com/".to_string(),
                    pinned: true,
                },
                ShortcutItem {
                    title: "YouTube".to_string(),
                    url: "https://www.youtube.com/".to_string(),
                    pinned: true,
                },
                ShortcutItem {
                    title: "MDN Docs".to_string(),
                    url: "https://developer.mozilla.org/".to_string(),
                    pinned: true,
                },
                ShortcutItem {
                    title: "Rust Docs".to_string(),
                    url: "https://doc.rust-lang.org/".to_string(),
                    pinned: false,
                },
            ],
            scratchpad: String::new(),
            adblock_allowlist: Vec::new(),
        }
    }
}

impl YuukaaConfig {
    pub fn apply_privacy_preset(&mut self, preset: PrivacyPreset) {
        self.privacy_preset = preset;
        match preset {
            PrivacyPreset::Standard => {
                self.adblock_enabled = true;
                self.cosmetic_filter = true;
                self.strip_tracking_params = true;
                self.https_only = true;
                self.anti_fingerprint = false;
                self.send_gpc_dnt = true;
            }
            PrivacyPreset::Strict => {
                self.adblock_enabled = true;
                self.cosmetic_filter = true;
                self.strip_tracking_params = true;
                self.https_only = true;
                self.anti_fingerprint = true;
                self.send_gpc_dnt = true;
                self.online_suggest_opt_in = false;
                self.save_history = false;
            }
            PrivacyPreset::Developer => {
                self.adblock_enabled = true;
                self.cosmetic_filter = true;
                self.strip_tracking_params = true;
                self.https_only = false; // Allow local HTTP dev servers cleanly
                self.anti_fingerprint = false;
                self.send_gpc_dnt = true;
            }
        }
    }

    pub fn load_or_default(path: &Path) -> Self {
        let Ok(raw) = fs::read_to_string(path) else {
            return Self::default();
        };
        Self::parse_or_migrate(&raw, |p| Path::new(p).exists())
    }

    pub fn parse_or_migrate<F>(raw: &str, path_exists: F) -> Self
    where
        F: Fn(&str) -> bool,
    {
        if let Ok(mut cfg) = serde_json::from_str::<YuukaaConfig>(raw)
            && raw.contains("\"schema_version\"")
        {
            if !cfg.bg_image.is_empty() && !path_exists(&cfg.bg_image) {
                cfg.bg_image.clear();
            }
            cfg.schema_version = CURRENT_SCHEMA_VERSION;
            return cfg;
        }
        Self::migrate_legacy_v14(raw, path_exists)
    }

    /// Migrates the legacy Python v14 `config.json` format safely.
    pub fn migrate_legacy_v14<F>(raw: &str, path_exists: F) -> Self
    where
        F: Fn(&str) -> bool,
    {
        let mut cfg = Self::default();
        let Ok(val) = serde_json::from_str::<serde_json::Value>(raw) else {
            return cfg;
        };

        if let Some(theme) = val.get("theme").and_then(|v| v.as_str()) {
            cfg.theme = match theme.to_ascii_lowercase().as_str() {
                "light" => ThemeMode::Light,
                "system" => ThemeMode::System,
                _ => ThemeMode::Dark,
            };
        }

        if let Some(eng) = val.get("engine").and_then(|v| v.as_str()) {
            cfg.search_engine = SearchEngine::from_id(eng);
        }

        if let Some(dns) = val.get("dns").and_then(|v| v.as_str()) {
            cfg.dns_provider = DnsProvider::from_id(dns);
        }

        if let Some(custom) = val.get("customDns").and_then(|v| v.as_str())
            && crate::dns::validate_doh_url(custom).is_ok()
        {
            cfg.custom_dns_url = custom.to_string();
        }

        if let Some(dl) = val.get("download_path").and_then(|v| v.as_str())
            && !dl.trim().is_empty()
        {
            cfg.download_path = dl.replace('/', if cfg!(windows) { "\\" } else { "/" });
        }

        if let Some(bg) = val.get("bg_image").and_then(|v| v.as_str())
            && !bg.trim().is_empty()
            && path_exists(bg)
        {
            cfg.bg_image = bg.to_string();
        }

        cfg
    }

    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent).map_err(|e| format!("create config dir: {e}"))?;
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        atomic_write(path, json.as_bytes())
    }
}

pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let tmp = PathBuf::from(format!("{}.tmp", path.display()));
    fs::write(&tmp, bytes).map_err(|e| format!("write temp file: {e}"))?;
    if path.exists() {
        let _ = fs::remove_file(path);
    }
    fs::rename(&tmp, path).map_err(|e| format!("rename temp file: {e}"))
}

fn default_download_dir() -> String {
    dirs::download_dir()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| "Downloads".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_legacy_python_v14_config_with_missing_bg_fallback() {
        let legacy = r#"{"theme": "dark", "engine": "google", "dns": "adguard", "customDns": "https://dns.adguard-dns.com/dns-query", "download_path": "C:/Users/azism/Downloads", "bg_image": "G:/Download/missing.jpeg"}"#;
        let cfg = YuukaaConfig::parse_or_migrate(legacy, |_| false);
        assert_eq!(cfg.theme, ThemeMode::Dark);
        assert_eq!(cfg.search_engine, SearchEngine::Google);
        assert_eq!(cfg.dns_provider, DnsProvider::AdGuard);
        assert_eq!(cfg.custom_dns_url, "https://dns.adguard-dns.com/dns-query");
        assert!(cfg.bg_image.is_empty());
        assert!(!cfg.online_suggest_opt_in);
        assert_eq!(cfg.schema_version, CURRENT_SCHEMA_VERSION);
    }

    #[test]
    fn migrates_legacy_config_keeping_existing_bg() {
        let legacy = r#"{"theme": "light", "engine": "bing", "dns": "cloudflare", "bg_image": "C:/wall/a.png"}"#;
        let cfg = YuukaaConfig::parse_or_migrate(legacy, |p| p == "C:/wall/a.png");
        assert_eq!(cfg.theme, ThemeMode::Light);
        assert_eq!(cfg.search_engine, SearchEngine::Bing);
        assert_eq!(cfg.dns_provider, DnsProvider::Cloudflare);
        assert_eq!(cfg.bg_image, "C:/wall/a.png");
    }

    #[test]
    fn strict_preset_disables_history_and_online_suggest() {
        let mut cfg = YuukaaConfig {
            online_suggest_opt_in: true,
            save_history: true,
            ..Default::default()
        };
        cfg.apply_privacy_preset(PrivacyPreset::Strict);
        assert!(!cfg.online_suggest_opt_in);
        assert!(!cfg.save_history);
        assert!(cfg.anti_fingerprint);
        assert!(cfg.https_only);
    }

    #[test]
    fn developer_preset_allows_local_http() {
        let mut cfg = YuukaaConfig::default();
        cfg.apply_privacy_preset(PrivacyPreset::Developer);
        assert!(!cfg.https_only);
        assert!(cfg.adblock_enabled);
    }
}
