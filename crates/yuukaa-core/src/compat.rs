//! Cross-platform compatibility guards & regression tests for legacy Python,
//! Windows 10/11 differences, WebView2 runtime detection, DPI bounds clamping,
//! and JDK 22 vs JBR 25 Android toolchain checks.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TabLifecycle {
    Loading,
    Active,
    Fullscreen,
    Sleeping,
    Closed,
}

impl TabLifecycle {
    pub fn enter_fullscreen(self) -> Self {
        match self {
            Self::Active | Self::Loading => Self::Fullscreen,
            other => other,
        }
    }

    pub fn exit_fullscreen(self) -> Self {
        match self {
            Self::Fullscreen => Self::Active,
            other => other,
        }
    }

    pub fn sleep(self) -> Self {
        match self {
            Self::Active | Self::Loading => Self::Sleeping,
            other => other,
        }
    }

    pub fn wake(self) -> Self {
        match self {
            Self::Sleeping => Self::Active,
            other => other,
        }
    }

    pub fn close(self) -> Self {
        Self::Closed
    }

    /// Prevents legacy Python crash (`QWidget has been deleted` during fullscreen resize).
    pub fn can_resize_webview(self) -> bool {
        !matches!(self, Self::Closed | Self::Sleeping)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VisualTier {
    Windows11Mica,
    Windows10Frosted,
    Standard,
}

pub fn detect_visual_tier(windows_build: Option<u32>) -> VisualTier {
    match windows_build {
        Some(b) if b >= 22000 => VisualTier::Windows11Mica,
        Some(b) if b >= 19041 => VisualTier::Windows10Frosted,
        _ => VisualTier::Standard,
    }
}

/// Parses an Evergreen WebView2 runtime version string like `131.0.2903.112`.
pub fn parse_webview2_major(version: &str) -> Option<u32> {
    version.trim().split('.').next()?.parse::<u32>().ok()
}

pub fn is_webview2_supported(version: &str) -> bool {
    parse_webview2_major(version).is_some_and(|major| major >= 100)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Clamps popup or console bounds into the monitor work area (supports negative secondary monitors on Win10).
pub fn clamp_bounds_to_work_area(popup: Rect, work_area: Rect) -> Rect {
    let w = popup.width.min(work_area.width).max(120);
    let h = popup.height.min(work_area.height).max(80);
    let max_x = work_area.x + (work_area.width - w);
    let max_y = work_area.y + (work_area.height - h);
    let x = popup.x.clamp(work_area.x, max_x);
    let y = popup.y.clamp(work_area.y, max_y);
    Rect {
        x,
        y,
        width: w,
        height: h,
    }
}

/// Parses Java major version from `java -version` stderr (e.g. `22.0.2`, `25.0.4.1`, `1.8.0_401`).
pub fn parse_java_major_version(output: &str) -> Option<u32> {
    for token in output.split(|c: char| c.is_whitespace() || c == '"') {
        if token.is_empty() {
            continue;
        }
        if let Some(rest) = token.strip_prefix("1.") {
            if let Some(major) = rest.split('.').next().and_then(|s| s.parse::<u32>().ok()) {
                return Some(major);
            }
        } else if token.contains('.') && token.bytes().next().is_some_and(|b| b.is_ascii_digit())
            && let Some(major) = token.split('.').next().and_then(|s| s.parse::<u32>().ok())
            && (9..=99).contains(&major)
        {
            return Some(major);
        }
    }
    None
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JdkCompat {
    Recommended(u32),
    NeedsGradlePin { found: u32, reason: String },
    Unsupported(String),
}

/// Guards against the Windows JDK 22 vs Android Studio JBR 25 mismatch noted in `designapk.md`.
pub fn check_android_jdk_compatibility(java_version_output: &str) -> JdkCompat {
    let Some(major) = parse_java_major_version(java_version_output) else {
        return JdkCompat::Unsupported("Tidak dapat mendeteksi versi JDK.".to_string());
    };
    if (17..=21).contains(&major) {
        JdkCompat::Recommended(major)
    } else if major >= 22 {
        JdkCompat::NeedsGradlePin {
            found: major,
            reason: format!(
                "JDK {major} terdeteksi; kunci jvmToolchain/sourceCompatibility ke 17 di Gradle agar AGP stabil di Windows 10/11."
            ),
        }
    } else {
        JdkCompat::Unsupported(format!("JDK {major} terlalu lama (minimal JDK 17)."))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShortcutAction {
    NewTab,
    CloseTab,
    ReopenClosedTab,
    Reload,
    HardReload,
    FocusAddressBar,
    CommandPalette,
    FindInPage,
    ToggleConsole,
    OpenDevTools,
    ToggleFullscreen,
    Escape,
    NewIncognitoTab,
    Back,
    Forward,
    SwitchTab(usize),
}

/// Computes exact physical pixel bounds for the active tab WebView directly from the
/// host window's true Win32 `inner_size()` — avoiding async `getBoundingClientRect()`
/// races and DPI mismatch gaps (e.g. 384px right strip on 1920x1080 @ 125%).
#[allow(clippy::too_many_arguments)]
pub fn compute_content_rect_physical(
    win_width_px: u32,
    win_height_px: u32,
    scale_factor: f64,
    header_logical_h: f64,
    sidebar_logical_w: f64,
    console_dock_right: bool,
    console_logical_size: f64,
    console_open: bool,
    fullscreen: bool,
) -> Rect {
    let w = win_width_px.max(1) as i32;
    let h = win_height_px.max(1) as i32;
    if fullscreen {
        return Rect {
            x: 0,
            y: 0,
            width: w,
            height: h,
        };
    }

    let s = if scale_factor.is_finite() && scale_factor > 0.25 {
        scale_factor
    } else {
        1.0
    };
    let left = (sidebar_logical_w.max(0.0) * s).round() as i32;
    let top = (header_logical_h.max(0.0) * s).round() as i32;
    let c_px = if console_open {
        (console_logical_size.max(0.0) * s).round() as i32
    } else {
        0
    };

    let right_trim = if console_dock_right { c_px } else { 0 };
    let bottom_trim = if console_dock_right { 0 } else { c_px };

    let cw = (w - left - right_trim).max(100);
    let ch = (h - top - bottom_trim).max(80);
    Rect {
        x: left,
        y: top,
        width: cw,
        height: ch,
    }
}

/// Maps Win32 virtual key codes from WebView2 `AcceleratorKeyPressed` to `ShortcutAction`.
/// Replaces low-level `WH_KEYBOARD_LL` hooks cleanly so shortcuts work inside YouTube/web content.
pub fn parse_vk_shortcut(ctrl: bool, shift: bool, alt: bool, vk: u32) -> Option<ShortcutAction> {
    let key = match vk {
        0x41..=0x5A => ((vk as u8) as char).to_ascii_lowercase().to_string(), // A..Z
        0x30..=0x39 => ((vk as u8) as char).to_string(),                       // 0..9
        0x1B => "escape".to_string(),
        0x25 => "left".to_string(),
        0x27 => "right".to_string(),
        0x74 => "f5".to_string(),
        0x7A => "f11".to_string(),
        0x7B => "f12".to_string(),
        _ => return None,
    };
    parse_shortcut(ctrl, shift, alt, &key)
}

/// Safe cross-platform shortcut mapping (replaces the unsafe Win32 `WH_KEYBOARD_LL` ctypes hook).
pub fn parse_shortcut(ctrl: bool, shift: bool, alt: bool, key: &str) -> Option<ShortcutAction> {
    let k = key.to_ascii_lowercase();
    if ctrl && !shift && !alt {
        return match k.as_str() {
            "t" => Some(ShortcutAction::NewTab),
            "w" => Some(ShortcutAction::CloseTab),
            "r" => Some(ShortcutAction::Reload),
            "l" => Some(ShortcutAction::FocusAddressBar),
            "k" => Some(ShortcutAction::CommandPalette),
            "f" => Some(ShortcutAction::FindInPage),
            "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" => {
                let idx = k.parse::<usize>().ok()? - 1;
                Some(ShortcutAction::SwitchTab(idx))
            }
            _ => None,
        };
    }
    if ctrl && shift && !alt {
        return match k.as_str() {
            "t" => Some(ShortcutAction::ReopenClosedTab),
            "r" => Some(ShortcutAction::HardReload),
            "j" => Some(ShortcutAction::ToggleConsole),
            "i" => Some(ShortcutAction::OpenDevTools),
            "n" => Some(ShortcutAction::NewIncognitoTab),
            _ => None,
        };
    }
    if alt && !ctrl && !shift {
        return match k.as_str() {
            "arrowleft" | "left" => Some(ShortcutAction::Back),
            "arrowright" | "right" => Some(ShortcutAction::Forward),
            _ => None,
        };
    }
    match k.as_str() {
        "f5" => Some(ShortcutAction::Reload),
        "f11" => Some(ShortcutAction::ToggleFullscreen),
        "f12" => Some(ShortcutAction::OpenDevTools),
        "escape" | "esc" => Some(ShortcutAction::Escape),
        _ => None,
    }
}

/// Safe writable app data paths (never writes config/bookmarks into read-only `Program Files`).
#[derive(Debug, Clone)]
pub struct AppPaths {
    pub data_dir: PathBuf,
    pub config_file: PathBuf,
    pub bookmarks_file: PathBuf,
    pub history_file: PathBuf,
    pub webview_profile_dir: PathBuf,
}

impl AppPaths {
    pub fn resolve() -> Self {
        let base = dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("YuukaaBrowser");
        Self::from_base(base)
    }

    pub fn from_base(data_dir: PathBuf) -> Self {
        Self {
            config_file: data_dir.join("config.json"),
            bookmarks_file: data_dir.join("bookmarks.json"),
            history_file: data_dir.join("history.json"),
            webview_profile_dir: data_dir.join("profile"),
            data_dir,
        }
    }
}

/// Verifies an opt-in update artifact against an expected SHA-256 hex digest.
pub fn verify_sha256_hex(bytes: &[u8], expected_hex: &str) -> bool {
    let expected = expected_hex.trim().to_ascii_lowercase();
    if expected.len() != 64 {
        return false;
    }
    let actual: String = Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    crate::sync::constant_time_eq(actual.as_bytes(), expected.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fullscreen_exit_on_closed_or_sleeping_tab_never_allows_resize() {
        let closed = TabLifecycle::Fullscreen.close().exit_fullscreen();
        assert_eq!(closed, TabLifecycle::Closed);
        assert!(!closed.can_resize_webview());

        let sleeping = TabLifecycle::Active.sleep();
        assert!(!sleeping.can_resize_webview());
        assert!(sleeping.wake().enter_fullscreen().can_resize_webview());
    }

    #[test]
    fn win10_and_win11_visual_tier_detection() {
        assert_eq!(detect_visual_tier(Some(19045)), VisualTier::Windows10Frosted);
        assert_eq!(detect_visual_tier(Some(22000)), VisualTier::Windows11Mica);
        assert_eq!(detect_visual_tier(Some(26100)), VisualTier::Windows11Mica);
        assert_eq!(detect_visual_tier(None), VisualTier::Standard);
    }

    #[test]
    fn webview2_runtime_check() {
        assert!(is_webview2_supported("131.0.2903.112"));
        assert!(!is_webview2_supported("88.0.705.50"));
        assert!(!is_webview2_supported(""));
    }

    #[test]
    fn clamps_popup_on_negative_secondary_monitor_dpi_bounds() {
        let work = Rect { x: -1920, y: 0, width: 1920, height: 1040 };
        let pop = Rect { x: -2100, y: 900, width: 420, height: 320 };
        let clamped = clamp_bounds_to_work_area(pop, work);
        assert_eq!(clamped.x, -1920);
        assert_eq!(clamped.y, 720);
    }

    #[test]
    fn catches_jdk22_and_jbr25_for_android_gradle_pinning() {
        let jbr = "openjdk version \"25.0.4.1\" 2026-08-18";
        let jdk22 = "java version \"22.0.2\" 2024-07-16";
        let jdk17 = "openjdk version \"17.0.12\" 2024-07-16";
        let jdk8 = "java version \"1.8.0_401\"";

        assert!(matches!(check_android_jdk_compatibility(jbr), JdkCompat::NeedsGradlePin { found: 25, .. }));
        assert!(matches!(check_android_jdk_compatibility(jdk22), JdkCompat::NeedsGradlePin { found: 22, .. }));
        assert_eq!(check_android_jdk_compatibility(jdk17), JdkCompat::Recommended(17));
        assert!(matches!(check_android_jdk_compatibility(jdk8), JdkCompat::Unsupported(_)));
    }

    #[test]
    fn shortcut_mappings_replace_win32_hook() {
        assert_eq!(parse_shortcut(true, false, false, "t"), Some(ShortcutAction::NewTab));
        assert_eq!(parse_shortcut(true, true, false, "j"), Some(ShortcutAction::ToggleConsole));
        assert_eq!(parse_shortcut(true, false, false, "k"), Some(ShortcutAction::CommandPalette));
        assert_eq!(parse_shortcut(true, false, false, "3"), Some(ShortcutAction::SwitchTab(2)));
        assert_eq!(parse_shortcut(false, false, true, "Left"), Some(ShortcutAction::Back));
        assert_eq!(parse_shortcut(false, false, false, "F12"), Some(ShortcutAction::OpenDevTools));
        // Virtual key mapping for WebView2 AcceleratorKeyPressed
        assert_eq!(parse_vk_shortcut(true, false, false, 0x54), Some(ShortcutAction::NewTab));
        assert_eq!(parse_vk_shortcut(true, false, false, 0x57), Some(ShortcutAction::CloseTab));
        assert_eq!(parse_vk_shortcut(true, false, false, 0x46), Some(ShortcutAction::FindInPage));
        assert_eq!(parse_vk_shortcut(true, false, false, 0x31), Some(ShortcutAction::SwitchTab(0)));
        assert_eq!(parse_vk_shortcut(true, false, false, 0x39), Some(ShortcutAction::SwitchTab(8)));
        assert_eq!(parse_vk_shortcut(true, true, false, 0x4A), Some(ShortcutAction::ToggleConsole));
        assert_eq!(parse_vk_shortcut(false, false, false, 0x7A), Some(ShortcutAction::ToggleFullscreen));
        assert_eq!(parse_vk_shortcut(false, false, false, 0x1B), Some(ShortcutAction::Escape));
    }

    #[test]
    fn content_rect_physical_has_zero_gap_across_dpi_scales() {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let r = compute_content_rect_physical(1920, 1080, scale, 86.0, 0.0, false, 220.0, false, false);
            assert_eq!(r.x, 0);
            assert_eq!(r.x + r.width, 1920, "gap found at scale {scale}");
            assert_eq!(r.y + r.height, 1080, "bottom gap found at scale {scale}");
        }
        let fs = compute_content_rect_physical(1920, 1080, 1.25, 86.0, 212.0, true, 360.0, true, true);
        assert_eq!(fs, Rect { x: 0, y: 0, width: 1920, height: 1080 });
        let side = compute_content_rect_physical(1920, 1080, 1.25, 48.0, 212.0, true, 360.0, true, false);
        assert_eq!(side.x, 265);
        assert_eq!(side.x + side.width + 450, 1920);
    }

    #[test]
    fn sha256_update_verifier_works() {
        let expected = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";
        assert!(verify_sha256_hex(b"hello", expected));
        assert!(!verify_sha256_hex(b"hellx", expected));
    }
}
