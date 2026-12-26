//! Yuukaa Browser Core Library — pure Rust, zero UI dependency, zero telemetry.
//!
//! Shared across Windows Desktop (`yuukaa-desktop`), Android (`yuukaa-android-ffi`),
//! and future iOS (`WKWebView` + SwiftUI) targets.

pub mod adblock;
pub mod bookmarks;
pub mod compat;
pub mod config;
pub mod console;
pub mod dns;
pub mod downloads;
pub mod history;
pub mod omnibox;
pub mod privacy;
pub mod qr;
pub mod shims;
pub mod sync;
pub mod theme;

pub const APP_NAME: &str = "Yuukaa Browser";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const PUBLISHER: &str = "Azis Maulana (Yuukaa Developer)";
pub const USER_AGENT_PRODUCT: &str = concat!("YuukaaBrowser/", env!("CARGO_PKG_VERSION"));
pub const DEFAULT_ADBLOCK_LIST: &str = include_str!("../../../adblock.txt");

/// Load the bundled 89k+ line AdBlock list into an engine instance.
pub fn bundled_adblock() -> adblock::AdBlockEngine {
    adblock::AdBlockEngine::from_filter_list(DEFAULT_ADBLOCK_LIST)
}
