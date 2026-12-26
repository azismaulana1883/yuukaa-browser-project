#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod adblock_hook;
mod protocols;
mod webview_events;
mod win_platform;

use std::collections::HashMap;
use std::fs;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::Deserialize;
use tao::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::window::{Fullscreen, Window, WindowBuilder};
use url::Url;
use wry::{MemoryUsageLevel, Rect, WebContext, WebView, WebViewBuilder};
use yuukaa_core::adblock::AdBlockEngine;
use yuukaa_core::bookmarks::{Bookmark, BookmarkStore};
use yuukaa_core::compat::{self, AppPaths, ShortcutAction, TabLifecycle};
use yuukaa_core::config::{ConsoleDock, DesktopLayout, YuukaaConfig};
use yuukaa_core::console::{ConsoleBuffer, ConsoleLevel};
use yuukaa_core::dns::{self, DnsProvider};
use yuukaa_core::downloads::{self, DownloadHandle, DownloadItem};
use yuukaa_core::history::HistoryStore;
use yuukaa_core::omnibox::{self, SearchEngine};
use yuukaa_core::privacy::{self, PrivacyPreset};
use yuukaa_core::shims;
use yuukaa_core::sync::{self, SyncBundle};
use yuukaa_core::theme::ThemeMode;

#[cfg(windows)]
use tao::platform::windows::WindowExtWindows;
#[cfg(windows)]
use wry::{WebViewBuilderExtWindows, WebViewExtWindows};

pub struct TabMeta {
    pub id: u64,
    pub title: String,
    pub url: String,
    pub favicon: Option<String>,
    pub incognito: bool,
    pub lifecycle: TabLifecycle,
    pub last_accessed: Instant,
    pub console: ConsoleBuffer,
}

#[derive(Debug, Clone, Copy)]
pub struct ChromeMetrics {
    pub header_h: f64,
    pub sidebar_w: f64,
    pub console_dock_right: bool,
    pub console_size: f64,
    pub omni_x: f64,
    pub omni_y: f64,
    pub omni_w: f64,
    pub menu_x: f64,
    pub menu_y: f64,
}

impl Default for ChromeMetrics {
    fn default() -> Self {
        Self {
            header_h: 84.0,
            sidebar_w: 0.0,
            console_dock_right: false,
            console_size: 220.0,
            omni_x: 160.0,
            omni_y: 84.0,
            omni_w: 580.0,
            menu_x: 1320.0,
            menu_y: 84.0,
        }
    }
}

pub struct AppState {
    pub paths: AppPaths,
    pub config: YuukaaConfig,
    pub adblock: AdBlockEngine,
    pub bookmarks: BookmarkStore,
    pub history: HistoryStore,
    pub downloads: Arc<Mutex<Vec<DownloadItem>>>,
    pub download_handles: HashMap<String, DownloadHandle>,
    pub tabs: Vec<TabMeta>,
    pub active_tab_id: Option<u64>,
    pub closed_urls: Vec<String>,
    pub console_open: bool,
    pub overlay_open: bool,
    pub chrome: ChromeMetrics,
    pub viewport_phys: compat::Rect,
    pub viewport: Rect,
}

impl AppState {
    pub fn load() -> Self {
        let paths = AppPaths::resolve();
        let _ = fs::create_dir_all(&paths.data_dir);
        let config = YuukaaConfig::load_or_default(&paths.config_file);
        let mut adblock = yuukaa_core::bundled_adblock();
        adblock.set_enabled(config.adblock_enabled);
        adblock.set_site_allowlist(&config.adblock_allowlist);

        let bookmarks = BookmarkStore::load_or_default(&paths.bookmarks_file);
        let history = HistoryStore::load_or_default(&paths.history_file);

        Self {
            paths,
            config,
            adblock,
            bookmarks,
            history,
            downloads: Arc::new(Mutex::new(Vec::new())),
            download_handles: HashMap::new(),
            tabs: Vec::new(),
            active_tab_id: None,
            closed_urls: Vec::new(),
            console_open: false,
            overlay_open: false,
            chrome: ChromeMetrics::default(),
            viewport_phys: compat::Rect {
                x: 0,
                y: 86,
                width: 1280,
                height: 660,
            },
            viewport: Rect {
                position: PhysicalPosition::new(0i32, 86i32).into(),
                size: PhysicalSize::new(1280u32, 660u32).into(),
            },
        }
    }

    pub fn save_config(&self) {
        let _ = self.config.save_to(&self.paths.config_file);
    }

    pub fn save_bookmarks(&self) {
        let _ = self.bookmarks.save_to(&self.paths.bookmarks_file);
    }

    pub fn save_history(&self) {
        if self.config.save_history {
            let _ = self.history.save_to(&self.paths.history_file);
        }
    }
}

#[derive(Debug)]
pub enum UserEvent {
    ShellIpc(String),
    TabIpc { tab_id: u64, body: String },
    TabTitle { tab_id: u64, title: String },
    TabFavicon { tab_id: u64, favicon: Option<String> },
    TabNavigate { tab_id: u64, url: String },
    NewTab { url: String, incognito: bool },
    StartDownload(String),
    SyncShell,
    StatusPill(String),
    DnsResult(dns::DnsTestResult),
    QrReady(String),
    SettingsToast(String),
    PickedFolder(String),
    PickedBg(String),
    SuggestionsReady {
        query: String,
        items: Vec<omnibox::SuggestionItem>,
        inline: Option<String>,
    },
    SuggestPick(String),
    SuggestHighlight(i32),
    SuggestHide,
    OpenMenu,
    MenuPick(String),
    Shortcut(ShortcutAction),
    HtmlFullscreen { tab_id: u64, enter: bool },
    ExportSyncPath { path: String, passphrase: String },
    ImportSyncPath { path: String, passphrase: String },
    MemoryTick,
}

#[derive(Deserialize)]
struct GenericMsg {
    #[serde(rename = "type")]
    kind: String,
    #[serde(flatten)]
    rest: serde_json::Value,
}

pub fn now_hms() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let h = (secs / 3600) % 24;
    let m = (secs / 60) % 60;
    let s = secs % 60;
    format!("{h:02}:{m:02}:{s:02}")
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn map_to_webview_url(raw: &str, incognito: bool) -> String {
    // wry::WebView::load_url omits wry's Windows `yuukaa://` -> `http://yuukaa.` rewrite,
    // so emit the workaround origin here so both new tabs and in-tab navigations resolve.
    #[cfg(windows)]
    let host_prefix = "http://yuukaa.localhost/";
    #[cfg(not(windows))]
    let host_prefix = "yuukaa://localhost/";

    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix("yuukaa://blocked") {
        return format!("{host_prefix}blocked.html{rest}");
    }
    let normalized = trimmed.trim_end_matches('/');
    match normalized {
        "yuukaa://home" | "" => {
            if incognito {
                format!("{host_prefix}incognito")
            } else {
                format!("{host_prefix}home.html")
            }
        }
        "yuukaa://incognito" => format!("{host_prefix}incognito"),
        "yuukaa://settings" | "yuukaa://setelan" => format!("{host_prefix}settings.html"),
        "yuukaa://bookmarks" => format!("{host_prefix}bookmarks.html"),
        "yuukaa://history" => format!("{host_prefix}history.html"),
        "yuukaa://downloads" => format!("{host_prefix}downloads.html"),
        other => other.to_string(),
    }
}

fn prettify_url(raw: &str) -> String {
    if raw.contains("yuukaa.localhost/home") || raw.contains("yuukaa://localhost/home") || raw == "yuukaa://home" {
        "yuukaa://home".to_string()
    } else if raw.contains("yuukaa.localhost/incognito") || raw.contains("yuukaa://localhost/incognito") {
        "yuukaa://incognito".to_string()
    } else if raw.contains("yuukaa.localhost/settings") || raw.contains("yuukaa://localhost/settings") {
        "yuukaa://settings".to_string()
    } else if raw.contains("yuukaa.localhost/bookmarks") || raw.contains("yuukaa://localhost/bookmarks") {
        "yuukaa://bookmarks".to_string()
    } else if raw.contains("yuukaa.localhost/history") || raw.contains("yuukaa://localhost/history") {
        "yuukaa://history".to_string()
    } else if raw.contains("yuukaa.localhost/downloads") || raw.contains("yuukaa://localhost/downloads") {
        "yuukaa://downloads".to_string()
    } else {
        raw.to_string()
    }
}

fn is_dark(cfg: &YuukaaConfig) -> bool {
    let sys_dark = win_platform::detect_system_dark_mode();
    cfg.theme.resolve_dark(sys_dark)
}

fn broadcast_internal_state(tabs_wv: &HashMap<u64, WebView>, state: &Arc<Mutex<AppState>>) {
    let targets: Vec<(u64, String, bool)> = {
        let Ok(st) = state.lock() else {
            return;
        };
        st.tabs
            .iter()
            .map(|t| (t.id, prettify_url(&t.url), t.incognito))
            .collect()
    };
    let dark = is_dark(&state.lock().unwrap().config);
    for (id, url, inc) in targets {
        let Some(wv) = tabs_wv.get(&id) else {
            continue;
        };
        #[cfg(windows)]
        let _ = wv.set_theme(if dark { wry::Theme::Dark } else { wry::Theme::Light });

        let payload = if url == "yuukaa://home" || url == "yuukaa://incognito" {
            Some(protocols::build_home_init(state, inc))
        } else if url == "yuukaa://settings" {
            Some(protocols::build_settings_init(state))
        } else if url == "yuukaa://bookmarks" {
            Some(protocols::build_page_init(state, "bookmarks", None, None))
        } else if url == "yuukaa://history" {
            Some(protocols::build_page_init(state, "history", None, None))
        } else if url == "yuukaa://downloads" {
            Some(protocols::build_page_init(state, "downloads", None, None))
        } else {
            None
        };
        if let Some(json) = payload {
            let _ = wv.evaluate_script(&format!(
                "window.__yuukaaReceiveState && window.__yuukaaReceiveState({json});"
            ));
        }
    }
}

fn build_shell_payload(st: &AppState) -> serde_json::Value {
    let active = st.tabs.iter().find(|t| Some(t.id) == st.active_tab_id);
    let current_url = active.map(|t| prettify_url(&t.url)).unwrap_or_default();
    let current_host = Url::parse(&current_url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_string))
        .unwrap_or_default();
    let downloads_active = st
        .downloads
        .lock()
        .map(|d| d.iter().filter(|x| matches!(x.status, downloads::DownloadStatus::Downloading | downloads::DownloadStatus::Queued)).count())
        .unwrap_or(0);
    let (console_logs, console_errors) = match active {
        Some(t) => (
            t.console.filter(None, "").into_iter().cloned().collect::<Vec<_>>(),
            t.console.error_count(),
        ),
        None => (Vec::new(), 0),
    };
    let tabs_json: Vec<serde_json::Value> = st
        .tabs
        .iter()
        .map(|t| {
            serde_json::json!({
                "id": t.id,
                "title": t.title,
                "favicon": t.favicon,
                "incognito": t.incognito,
                "sleeping": t.lifecycle == TabLifecycle::Sleeping,
            })
        })
        .collect();

    serde_json::json!({
        "theme_mode": st.config.theme.id(),
        "effective_theme": if is_dark(&st.config) { "dark" } else { "light" },
        "accent": st.config.accent.id(),
        "layout": st.config.layout,
        "console_dock": st.config.console_dock,
        "console_open": st.console_open,
        "density": st.config.density,
        "dns_label": st.config.dns_provider.label(),
        "tabs": tabs_json,
        "active_tab_id": st.active_tab_id,
        "current_url": current_url,
        "current_host": current_host,
        "is_bookmarked": st.bookmarks.is_bookmarked(&current_url),
        "site_allowlisted": st.adblock.is_site_allowlisted(&current_host),
        "blocked_total": st.adblock.total_blocked(),
        "recent_blocks": st.adblock.recent_blocks(),
        "console_logs": console_logs,
        "console_errors": console_errors,
        "downloads_active": downloads_active,
        "bookmarks": st.bookmarks.items,
        "history": st.history.entries.iter().take(40).collect::<Vec<_>>(),
    })
}

fn push_shell_state(shell: &WebView, state: &Arc<Mutex<AppState>>) {
    if let Ok(st) = state.lock() {
        let json = build_shell_payload(&st).to_string();
        let _ = shell.evaluate_script(&format!("window.__yuukaaShellState && window.__yuukaaShellState({json});"));
    }
}

fn apply_tab_visibility_and_bounds(
    tabs_wv: &HashMap<u64, WebView>,
    state: &Arc<Mutex<AppState>>,
) {
    let (active_id, overlay_open, viewport_phys, can_resize_map): (
        Option<u64>,
        bool,
        compat::Rect,
        HashMap<u64, bool>,
    ) = {
        let Ok(st) = state.lock() else {
            return;
        };
        let map = st
            .tabs
            .iter()
            .map(|t| (t.id, t.lifecycle.can_resize_webview()))
            .collect();
        (st.active_tab_id, st.overlay_open, st.viewport_phys, map)
    };

    for (&id, wv) in tabs_wv {
        let is_active = Some(id) == active_id;
        let show = is_active && !overlay_open;
        let _ = wv.set_visible(show);
        if show && can_resize_map.get(&id).copied().unwrap_or(false) {
            webview_events::set_webview_rect_physical(wv, viewport_phys);
        }
    }
}

fn recalc_and_apply_bounds(
    window: &Window,
    shell_wv: &WebView,
    tabs_wv: &HashMap<u64, WebView>,
    state: &Arc<Mutex<AppState>>,
    is_fullscreen: bool,
) {
    let win_size = window.inner_size();
    let scale = window.scale_factor();
    if win_size.width == 0 || win_size.height == 0 {
        return;
    }

    if !is_fullscreen {
        let _ = shell_wv.set_visible(true);
        webview_events::set_shell_bounds_physical(shell_wv, win_size.width, win_size.height);
    } else {
        let _ = shell_wv.set_visible(false);
    }

    let rect = {
        let Ok(mut st) = state.lock() else {
            return;
        };
        let r = compat::compute_content_rect_physical(
            win_size.width,
            win_size.height,
            scale,
            st.chrome.header_h,
            st.chrome.sidebar_w,
            st.chrome.console_dock_right,
            st.chrome.console_size,
            st.console_open,
            is_fullscreen,
        );
        st.viewport_phys = r;
        st.viewport = Rect {
            position: PhysicalPosition::new(r.x, r.y).into(),
            size: PhysicalSize::new(r.width.max(1) as u32, r.height.max(1) as u32).into(),
        };
        r
    };
    let _ = rect;
    apply_tab_visibility_and_bounds(tabs_wv, state);
}

#[allow(clippy::too_many_arguments)]
fn create_tab_webview(
    window: &tao::window::Window,
    web_ctx: &mut WebContext,
    tab_id: u64,
    initial_url: &str,
    incognito: bool,
    browser_args: &str,
    state: &Arc<Mutex<AppState>>,
    proxy: &EventLoopProxy<UserEvent>,
) -> wry::Result<WebView> {
    let st_proto = Arc::clone(state);
    let st_nav = Arc::clone(state);
    let st_cfg = state.lock().unwrap().config.clone();
    let p_ipc = proxy.clone();
    let p_title = proxy.clone();
    let p_nav = proxy.clone();
    let p_nw = proxy.clone();
    let p_dl = proxy.clone();

    let viewport = state.lock().unwrap().viewport;
    let mapped_url = map_to_webview_url(initial_url, incognito);

    let mut init_script = String::from(shims::CONSOLE_BRIDGE_JS);
    if st_cfg.cosmetic_filter {
        init_script.push('\n');
        init_script.push_str(shims::COSMETIC_JS);
    }
    if st_cfg.anti_fingerprint {
        init_script.push('\n');
        init_script.push_str(shims::PRIVACY_SHIELD_JS);
    }

    let mut builder = WebViewBuilder::new_with_web_context(web_ctx)
        .with_bounds(viewport)
        .with_incognito(incognito)
        .with_devtools(true)
        .with_url(&mapped_url)
        .with_initialization_script(&init_script)
        .with_custom_protocol("yuukaa".to_string(), move |_id, req| {
            let uri = req.uri().to_string();
            protocols::handle_yuukaa_protocol(&uri, incognito, &st_proto)
        })
        .with_ipc_handler(move |req| {
            let _ = p_ipc.send_event(UserEvent::TabIpc {
                tab_id,
                body: req.body().clone(),
            });
        })
        .with_document_title_changed_handler(move |title| {
            let _ = p_title.send_event(UserEvent::TabTitle { tab_id, title });
        })
        .with_new_window_req_handler(move |url, _features| {
            if !url.is_empty() && url != "about:blank" {
                let _ = p_nw.send_event(UserEvent::NewTab { url, incognito });
            }
            wry::NewWindowResponse::Deny
        })
        .with_download_started_handler(move |url, _path| {
            let _ = p_dl.send_event(UserEvent::StartDownload(url));
            false
        })
        .with_navigation_handler(move |nav_url| {
            if nav_url.starts_with("yuukaa://")
                || nav_url.starts_with("http://yuukaa.")
                || nav_url.starts_with("https://yuukaa.")
                || nav_url == "about:blank"
            {
                let _ = p_nav.send_event(UserEvent::TabNavigate {
                    tab_id,
                    url: nav_url,
                });
                return true;
            }

            if downloads::is_download_url(&nav_url) {
                let _ = p_nav.send_event(UserEvent::StartDownload(nav_url));
                return false;
            }

            let (strip, https_only, blocked) = {
                let Ok(mut st) = st_nav.lock() else {
                    return true;
                };
                let b = st.adblock.check_and_record(&nav_url, None);
                (st.config.strip_tracking_params, st.config.https_only, b)
            };

            if let Some(evt) = blocked {
                let _ = p_nav.send_event(UserEvent::StatusPill(format!("Diblokir: {}", evt.domain)));
                let _ = p_nav.send_event(UserEvent::SyncShell);
                return false;
            }

            // Rewrite tracking params / HTTP upgrade cleanly when needed
            let mut clean = nav_url.clone();
            if https_only {
                clean = privacy::maybe_upgrade_https(&clean, true);
            }
            if strip {
                let (stripped, removed) = privacy::strip_tracking_params(&clean);
                if removed > 0 {
                    clean = stripped;
                    let _ = p_nav.send_event(UserEvent::StatusPill(format!(
                        "{removed} parameter pelacak dihapus"
                    )));
                }
            }
            if clean != nav_url {
                let _ = p_nav.send_event(UserEvent::TabNavigate {
                    tab_id,
                    url: clean,
                });
                // Still let load proceed? Trigger explicit redirect cleanly via event loop.
                return true;
            }

            let _ = p_nav.send_event(UserEvent::TabNavigate {
                tab_id,
                url: nav_url,
            });
            true
        });

    #[cfg(windows)]
    {
        builder = builder.with_additional_browser_args(browser_args);
        builder = builder.with_theme(if is_dark(&st_cfg) {
            wry::Theme::Dark
        } else {
            wry::Theme::Light
        });
    }

    let wv = builder.build_as_child(window)?;
    adblock_hook::attach_adblock_filter(&wv, tab_id, Arc::clone(state), proxy.clone());
    webview_events::attach_accelerators(&wv, proxy.clone());
    webview_events::attach_fullscreen_handler(&wv, tab_id, proxy.clone());
    webview_events::attach_favicon_handler(&wv, tab_id, proxy.clone());
    Ok(wv)
}

#[allow(clippy::too_many_arguments)]
fn spawn_new_tab(
    window: &tao::window::Window,
    web_ctx: &mut WebContext,
    tabs_wv: &mut HashMap<u64, WebView>,
    next_id: &mut u64,
    browser_args: &str,
    state: &Arc<Mutex<AppState>>,
    proxy: &EventLoopProxy<UserEvent>,
    raw_url: &str,
    incognito: bool,
) {
    let tab_id = *next_id;
    *next_id += 1;

    let resolved = {
        let st = state.lock().unwrap();
        omnibox::resolve_input(raw_url, st.config.search_engine, st.config.https_only)
    };
    let url = resolved.as_url_str().to_string();

    if let Ok(wv) = create_tab_webview(window, web_ctx, tab_id, &url, incognito, browser_args, state, proxy) {
        tabs_wv.insert(tab_id, wv);
        if let Ok(mut st) = state.lock() {
            let label = if incognito {
                "Incognito"
            } else if url == "yuukaa://settings" {
                "Settings"
            } else {
                "Home"
            };
            st.tabs.push(TabMeta {
                id: tab_id,
                title: label.to_string(),
                url,
                favicon: None,
                incognito,
                lifecycle: TabLifecycle::Active,
                last_accessed: Instant::now(),
                console: ConsoleBuffer::default(),
            });
            st.active_tab_id = Some(tab_id);
        }
        apply_tab_visibility_and_bounds(tabs_wv, state);
    }
}

fn main() {
    // Windows 10 safety: verify WebView2 Runtime exists before constructing window.
    if let Some(ver) = win_platform::detect_webview2_version() {
        if !yuukaa_core::compat::is_webview2_supported(&ver) {
            win_platform::show_error_dialog(
                "Yuukaa Browser — WebView2 Perlu Diperbarui",
                &format!("Versi WebView2 Runtime terdeteksi ({ver}) terlalu lama. Silakan perbarui Evergreen WebView2 Runtime dari Microsoft untuk pengalaman terbaik di Windows 10."),
            );
        }
    } else {
        win_platform::show_error_dialog(
            "Yuukaa Browser — WebView2 Tidak Ditemukan",
            "Microsoft Edge WebView2 Runtime belum terinstal di Windows ini. Silakan instal Evergreen WebView2 Runtime terlebih dahulu.",
        );
        return;
    }

    let state = Arc::new(Mutex::new(AppState::load()));
    let (browser_args, profile_dir, dark) = {
        let st = state.lock().unwrap();
        let args = dns::build_webview2_args(
            st.config.dns_provider,
            &st.config.custom_dns_url,
            st.config.send_gpc_dnt,
            st.config.hardware_accel,
        )
        .join(" ");
        (args, st.paths.webview_profile_dir.clone(), is_dark(&st.config))
    };

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    // Background memory saver tick (every 60s)
    {
        let p = proxy.clone();
        thread::spawn(move || loop {
            thread::sleep(Duration::from_secs(60));
            if p.send_event(UserEvent::MemoryTick).is_err() {
                break;
            }
        });
    }

    let window = WindowBuilder::new()
        .with_title(format!("{} v{}", yuukaa_core::APP_NAME, yuukaa_core::APP_VERSION))
        .with_inner_size(LogicalSize::new(1340.0, 820.0))
        .with_min_inner_size(LogicalSize::new(720.0, 480.0))
        .build(&event_loop)
        .expect("Failed to create window");

    #[cfg(windows)]
    win_platform::apply_window_chrome(window.hwnd(), dark);

    let mut web_ctx = WebContext::new(Some(profile_dir));
    let mut tabs_wv: HashMap<u64, WebView> = HashMap::new();
    let mut next_tab_id = 1u64;

    let shell_state = Arc::clone(&state);
    let shell_proxy = proxy.clone();
    let init_phys = window.inner_size();

    let mut shell_builder = WebViewBuilder::new_with_web_context(&mut web_ctx)
        .with_bounds(Rect {
            position: PhysicalPosition::new(0i32, 0i32).into(),
            size: init_phys.into(),
        })
        .with_url("yuukaa://localhost/shell.html")
        .with_custom_protocol("yuukaa".to_string(), move |_id, req| {
            let uri = req.uri().to_string();
            protocols::handle_yuukaa_protocol(&uri, false, &shell_state)
        })
        .with_ipc_handler(move |req| {
            let _ = shell_proxy.send_event(UserEvent::ShellIpc(req.body().clone()));
        });

    #[cfg(windows)]
    {
        shell_builder = shell_builder.with_additional_browser_args(&browser_args);
        shell_builder = shell_builder.with_theme(if dark {
            wry::Theme::Dark
        } else {
            wry::Theme::Light
        });
    }

    let shell_wv = shell_builder
        .build_as_child(&window)
        .expect("Failed to create Yuukaa shell WebView");
    webview_events::attach_accelerators(&shell_wv, proxy.clone());

    // Floating suggestion popup window (shares yuukaa.localhost origin -> minimal RAM,
    // zero video flicker, always above child tab WebViews, never steals focus from #omniInput).
    let mut suggest_win_builder = WindowBuilder::new()
        .with_title("Yuukaa Suggestions")
        .with_decorations(false)
        .with_visible(false)
        .with_focused(false)
        .with_always_on_top(true)
        .with_inner_size(LogicalSize::new(560.0, 260.0));
    #[cfg(windows)]
    {
        use tao::platform::windows::WindowBuilderExtWindows;
        suggest_win_builder = suggest_win_builder.with_skip_taskbar(true);
    }
    let suggest_win = suggest_win_builder
        .build(&event_loop)
        .expect("Failed to create suggestion popup window");
    webview_events::apply_no_activate_popup_style(&suggest_win);

    let sug_state = Arc::clone(&state);
    let sug_proxy = proxy.clone();
    let mut sug_builder = WebViewBuilder::new_with_web_context(&mut web_ctx)
        .with_url("yuukaa://localhost/suggest.html")
        .with_custom_protocol("yuukaa".to_string(), move |_id, req| {
            let uri = req.uri().to_string();
            protocols::handle_yuukaa_protocol(&uri, false, &sug_state)
        })
        .with_ipc_handler(move |req| {
            if let Ok(msg) = serde_json::from_str::<GenericMsg>(req.body()) {
                if msg.kind == "suggest_pick"
                    && let Some(val) = msg.rest.get("value").and_then(|v| v.as_str())
                {
                    let _ = sug_proxy.send_event(UserEvent::SuggestPick(val.to_string()));
                } else if msg.kind == "menu_pick"
                    && let Some(action) = msg.rest.get("action").and_then(|v| v.as_str())
                {
                    let _ = sug_proxy.send_event(UserEvent::MenuPick(action.to_string()));
                }
            }
        });
    #[cfg(windows)]
    {
        sug_builder = sug_builder.with_additional_browser_args(&browser_args);
        sug_builder = sug_builder.with_theme(if dark { wry::Theme::Dark } else { wry::Theme::Light });
    }
    let suggest_wv = sug_builder
        .build(&suggest_win)
        .expect("Failed to create suggestion popup WebView");
    webview_events::attach_accelerators(&suggest_wv, proxy.clone());

    spawn_new_tab(
        &window,
        &mut web_ctx,
        &mut tabs_wv,
        &mut next_tab_id,
        &browser_args,
        &state,
        &proxy,
        "yuukaa://home",
        false,
    );
    recalc_and_apply_bounds(&window, &shell_wv, &tabs_wv, &state, false);
    push_shell_state(&shell_wv, &state);

    let mut is_fullscreen = false;
    let mut was_maximized = false;
    let mut menu_open = false;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::NewEvents(StartCause::Init) => {
                recalc_and_apply_bounds(&window, &shell_wv, &tabs_wv, &state, is_fullscreen);
                push_shell_state(&shell_wv, &state);
            }
            Event::WindowEvent { window_id, event: WindowEvent::CloseRequested, .. }
                if window_id == window.id() =>
            {
                if let Ok(st) = state.lock() {
                    st.save_config();
                    st.save_bookmarks();
                    st.save_history();
                }
                *control_flow = ControlFlow::Exit;
            }
            Event::WindowEvent { window_id, event: WindowEvent::Resized(_), .. }
                if window_id == window.id() =>
            {
                menu_open = false;
                webview_events::hide_popup(&suggest_win);
                recalc_and_apply_bounds(&window, &shell_wv, &tabs_wv, &state, is_fullscreen);
            }
            Event::WindowEvent { window_id, event: WindowEvent::ScaleFactorChanged { .. }, .. }
                if window_id == window.id() =>
            {
                menu_open = false;
                webview_events::hide_popup(&suggest_win);
                recalc_and_apply_bounds(&window, &shell_wv, &tabs_wv, &state, is_fullscreen);
            }
            Event::WindowEvent { window_id, event: WindowEvent::Moved(_), .. }
                if window_id == window.id() =>
            {
                menu_open = false;
                webview_events::hide_popup(&suggest_win);
            }
            Event::UserEvent(ue) => match ue {
                UserEvent::SyncShell => {
                    push_shell_state(&shell_wv, &state);
                }
                UserEvent::StatusPill(msg) => {
                    let j = serde_json::json!(msg);
                    let _ = shell_wv.evaluate_script(&format!("window.__yuukaaStatusPill && window.__yuukaaStatusPill({j});"));
                }
                UserEvent::TabTitle { tab_id, title } => {
                    let clean = if title.trim().is_empty() { "Tab Baru".to_string() } else { title };
                    if let Ok(mut st) = state.lock() {
                        if let Some(t) = st.tabs.iter_mut().find(|x| x.id == tab_id) {
                            t.title = clean.clone();
                        }
                        if Some(tab_id) == st.active_tab_id {
                            window.set_title(&format!("{clean} — {}", yuukaa_core::APP_NAME));
                        }
                    }
                    push_shell_state(&shell_wv, &state);
                }
                UserEvent::TabFavicon { tab_id, favicon } => {
                    if let Ok(mut st) = state.lock()
                        && let Some(t) = st.tabs.iter_mut().find(|x| x.id == tab_id)
                    {
                        t.favicon = favicon;
                    }
                    push_shell_state(&shell_wv, &state);
                }
                UserEvent::TabNavigate { tab_id, url } => {
                    let pretty = prettify_url(&url);
                    if let Ok(mut st) = state.lock() {
                        let (incognito, title, save_hist) = {
                            if let Some(t) = st.tabs.iter_mut().find(|x| x.id == tab_id) {
                                t.url = pretty.clone();
                                if pretty.starts_with("yuukaa://") {
                                    t.favicon = None;
                                }
                                (t.incognito, t.title.clone(), st.config.save_history)
                            } else {
                                (true, String::new(), false)
                            }
                        };
                        if st.history.record(&title, &pretty, unix_now(), incognito, save_hist) {
                            st.save_history();
                        }
                    }
                    push_shell_state(&shell_wv, &state);
                }
                UserEvent::NewTab { url, incognito } => {
                    spawn_new_tab(&window, &mut web_ctx, &mut tabs_wv, &mut next_tab_id, &browser_args, &state, &proxy, &url, incognito);
                    push_shell_state(&shell_wv, &state);
                }
                UserEvent::StartDownload(url) => {
                    let (save_dir, send_gpc, downloads_arc) = {
                        let st = state.lock().unwrap();
                        (
                            std::path::PathBuf::from(&st.config.download_path),
                            st.config.send_gpc_dnt,
                            Arc::clone(&st.downloads),
                        )
                    };
                    let handle = downloads::spawn_download(url, save_dir, None, send_gpc, downloads_arc);
                    if let Ok(mut st) = state.lock() {
                        st.download_handles.insert(handle.id.clone(), handle);
                    }
                    let _ = proxy.send_event(UserEvent::StatusPill("Unduhan dimulai".to_string()));
                    push_shell_state(&shell_wv, &state);
                }
                UserEvent::DnsResult(res) => {
                    let j = serde_json::to_string(&res).unwrap_or_default();
                    if let Some(active) = state.lock().ok().and_then(|s| s.active_tab_id)
                        && let Some(wv) = tabs_wv.get(&active)
                    {
                        let _ = wv.evaluate_script(&format!("window.__yuukaaDnsResult && window.__yuukaaDnsResult({j});"));
                    }
                }
                UserEvent::QrReady(svg) => {
                    let j = serde_json::json!(svg);
                    if let Some(active) = state.lock().ok().and_then(|s| s.active_tab_id)
                        && let Some(wv) = tabs_wv.get(&active)
                    {
                        let _ = wv.evaluate_script(&format!("window.__yuukaaQrSvg && window.__yuukaaQrSvg({j});"));
                    }
                }
                UserEvent::SettingsToast(msg) => {
                    let j = serde_json::json!(msg);
                    if let Some(active) = state.lock().ok().and_then(|s| s.active_tab_id)
                        && let Some(wv) = tabs_wv.get(&active)
                    {
                        let _ = wv.evaluate_script(&format!("window.__yuukaaToast && window.__yuukaaToast({j});"));
                    }
                }
                UserEvent::PickedFolder(folder) => {
                    if let Ok(mut st) = state.lock() {
                        st.config.download_path = folder;
                        st.save_config();
                    }
                    if let Some(active) = state.lock().ok().and_then(|s| s.active_tab_id)
                        && let Some(wv) = tabs_wv.get(&active)
                    {
                        let init = protocols::build_settings_init(&state);
                        let _ = wv.evaluate_script(&format!("window.__yuukaaReceiveState && window.__yuukaaReceiveState({init});"));
                    }
                }
                UserEvent::PickedBg(path) => {
                    if let Ok(mut st) = state.lock() {
                        st.config.bg_image = path;
                        st.save_config();
                    }
                    broadcast_internal_state(&tabs_wv, &state);
                    let _ = proxy.send_event(UserEvent::SettingsToast("Background beranda diperbarui".to_string()));
                }
                UserEvent::SuggestionsReady { query, items, inline } => {
                    menu_open = false;
                    let shell_payload = serde_json::json!({
                        "items": items,
                        "inline": inline,
                    });
                    let _ = shell_wv.evaluate_script(&format!(
                        "window.__yuukaaSuggestions && window.__yuukaaSuggestions({shell_payload});"
                    ));
                    if items.is_empty() || is_fullscreen {
                        webview_events::hide_popup(&suggest_win);
                    } else {
                        let (theme_str, accent_id, ox, oy, ow) = {
                            let st = state.lock().unwrap();
                            (
                                if is_dark(&st.config) { "dark" } else { "light" },
                                st.config.accent.id(),
                                st.chrome.omni_x,
                                st.chrome.omni_y,
                                st.chrome.omni_w,
                            )
                        };
                        let scale = window.scale_factor();
                        let win_pos = window.inner_position().unwrap_or(PhysicalPosition::new(0, 0));
                        let pop_x = win_pos.x + (ox * scale).round() as i32;
                        let pop_y = win_pos.y + (oy * scale).round() as i32;
                        let pop_w = (ow.max(280.0) * scale).round() as i32;
                        let row_h = (40.0 * items.len().min(7) as f64 + 14.0).min(310.0);
                        let pop_h = (row_h * scale).round() as i32;
                        let payload = serde_json::json!({
                            "theme": theme_str,
                            "accent": accent_id,
                            "query": query,
                            "items": items,
                            "activeIdx": -1
                        });
                        let _ = suggest_wv.evaluate_script(&format!(
                            "window.__yuukaaSetSuggest && window.__yuukaaSetSuggest({payload});"
                        ));
                        webview_events::show_popup_no_activate(&suggest_win, pop_x, pop_y, pop_w, pop_h);
                    }
                }
                UserEvent::SuggestPick(val) => {
                    menu_open = false;
                    webview_events::hide_popup(&suggest_win);
                    let j = serde_json::json!(val);
                    let _ = shell_wv.evaluate_script(&format!(
                        "window.__yuukaaFillOmni && window.__yuukaaFillOmni({j});"
                    ));
                    let nav_msg = serde_json::json!({ "type": "navigate", "url": val }).to_string();
                    handle_ipc_message(
                        None,
                        &nav_msg,
                        &window,
                        &mut web_ctx,
                        &shell_wv,
                        &mut tabs_wv,
                        &mut next_tab_id,
                        &browser_args,
                        &mut is_fullscreen,
                        &state,
                        &proxy,
                    );
                }
                UserEvent::SuggestHighlight(idx) => {
                    let _ = suggest_wv.evaluate_script(&format!(
                        "window.__yuukaaSetActive && window.__yuukaaSetActive({idx});"
                    ));
                }
                UserEvent::SuggestHide => {
                    if !menu_open {
                        webview_events::hide_popup(&suggest_win);
                    }
                }
                UserEvent::OpenMenu => {
                    if menu_open || is_fullscreen {
                        menu_open = false;
                        webview_events::hide_popup(&suggest_win);
                    } else {
                        let (theme_str, accent_id, theme_mode_label, layout_label, mx, my) = {
                            let st = state.lock().unwrap();
                            let t_label = match st.config.theme {
                                ThemeMode::System => "Tema: System",
                                ThemeMode::Light => "Tema: Light",
                                ThemeMode::Dark => "Tema: Dark",
                            };
                            let l_label = match st.config.layout {
                                DesktopLayout::Horizontal => "Ganti ke Sidebar Tab",
                                DesktopLayout::Vertical => "Ganti ke Tab Atas",
                            };
                            (
                                if is_dark(&st.config) { "dark" } else { "light" },
                                st.config.accent.id(),
                                t_label,
                                l_label,
                                st.chrome.menu_x,
                                st.chrome.menu_y,
                            )
                        };
                        let menu_items = serde_json::json!([
                            { "label": "Tab Baru", "kbd": "Ctrl+T", "action": "new_tab" },
                            { "label": "Tab Incognito Baru", "kbd": "Ctrl+Shift+N", "action": "new_incognito" },
                            { "sep": true },
                            { "label": theme_mode_label, "kbd": "", "action": "toggle_theme" },
                            { "label": layout_label, "kbd": "", "action": "toggle_layout" },
                            { "sep": true },
                            { "label": "Bookmarks", "kbd": "", "action": "bookmarks" },
                            { "label": "Riwayat", "kbd": "", "action": "history" },
                            { "label": "Downloads", "kbd": "", "action": "downloads" },
                            { "sep": true },
                            { "label": "Developer Console", "kbd": "Ctrl+Shift+J", "action": "toggle_console" },
                            { "label": "DevTools", "kbd": "F12", "action": "open_devtools" },
                            { "label": "Flush RAM", "kbd": "", "action": "flush_ram" },
                            { "sep": true },
                            { "label": "Setelan", "kbd": "", "action": "settings" },
                            { "label": format!("Tentang Yuukaa v{}", yuukaa_core::APP_VERSION), "kbd": "", "action": "about" }
                        ]);
                        let payload = serde_json::json!({
                            "theme": theme_str,
                            "accent": accent_id,
                            "items": menu_items
                        });
                        let scale = window.scale_factor();
                        let win_pos = window.inner_position().unwrap_or(PhysicalPosition::new(0, 0));
                        let pop_w_logical = 252.0;
                        let pop_h_logical = 12.0 * 36.0 + 4.0 * 11.0 + 14.0;
                        let pop_w = (pop_w_logical * scale).round() as i32;
                        let pop_h = (pop_h_logical * scale).round() as i32;
                        let pop_x = win_pos.x + ((mx - pop_w_logical).max(8.0) * scale).round() as i32;
                        let pop_y = win_pos.y + (my * scale).round() as i32;
                        let _ = suggest_wv.evaluate_script(&format!(
                            "window.__yuukaaSetMenu && window.__yuukaaSetMenu({payload});"
                        ));
                        menu_open = true;
                        webview_events::show_popup_no_activate(&suggest_win, pop_x, pop_y, pop_w, pop_h);
                    }
                }
                UserEvent::MenuPick(action) => {
                    menu_open = false;
                    webview_events::hide_popup(&suggest_win);
                    let msg = match action.as_str() {
                        "new_tab" => Some(serde_json::json!({ "type": "new_tab", "incognito": false })),
                        "new_incognito" => Some(serde_json::json!({ "type": "new_tab", "incognito": true })),
                        "toggle_theme" => Some(serde_json::json!({ "type": "toggle_theme" })),
                        "toggle_layout" => Some(serde_json::json!({ "type": "toggle_layout" })),
                        "bookmarks" => Some(serde_json::json!({ "type": "navigate", "url": "yuukaa://bookmarks" })),
                        "history" => Some(serde_json::json!({ "type": "navigate", "url": "yuukaa://history" })),
                        "downloads" => Some(serde_json::json!({ "type": "navigate", "url": "yuukaa://downloads" })),
                        "toggle_console" => Some(serde_json::json!({ "type": "toggle_console" })),
                        "open_devtools" => Some(serde_json::json!({ "type": "open_devtools" })),
                        "flush_ram" => {
                            let _ = proxy.send_event(UserEvent::StatusPill("Tab latar ditidurkan".to_string()));
                            Some(serde_json::json!({ "type": "flush_ram" }))
                        }
                        "settings" | "about" => Some(serde_json::json!({ "type": "navigate", "url": "yuukaa://settings" })),
                        _ => None,
                    };
                    if let Some(m) = msg {
                        let s = m.to_string();
                        handle_ipc_message(
                            None,
                            &s,
                            &window,
                            &mut web_ctx,
                            &shell_wv,
                            &mut tabs_wv,
                            &mut next_tab_id,
                            &browser_args,
                            &mut is_fullscreen,
                            &state,
                            &proxy,
                        );
                    }
                }
                UserEvent::HtmlFullscreen { tab_id, enter } => {
                    let is_active = state.lock().ok().and_then(|s| s.active_tab_id) == Some(tab_id);
                    if is_active {
                        menu_open = false;
                        webview_events::hide_popup(&suggest_win);
                        if enter && !is_fullscreen {
                            was_maximized = window.is_maximized();
                            is_fullscreen = true;
                            window.set_fullscreen(Some(Fullscreen::Borderless(None)));
                        } else if !enter && is_fullscreen {
                            is_fullscreen = false;
                            window.set_fullscreen(None);
                            if was_maximized {
                                window.set_maximized(true);
                            }
                        }
                        if let Ok(mut st) = state.lock()
                            && let Some(t) = st.tabs.iter_mut().find(|x| x.id == tab_id)
                        {
                            t.lifecycle = if enter {
                                t.lifecycle.enter_fullscreen()
                            } else {
                                t.lifecycle.exit_fullscreen()
                            };
                        }
                        recalc_and_apply_bounds(&window, &shell_wv, &tabs_wv, &state, is_fullscreen);
                        if let Some(wv) = tabs_wv.get(&tab_id) {
                            webview_events::focus_webview(wv);
                        }
                    }
                }
                UserEvent::Shortcut(action) => {
                    match action {
                        ShortcutAction::NewTab => {
                            menu_open = false;
                            webview_events::hide_popup(&suggest_win);
                            spawn_new_tab(&window, &mut web_ctx, &mut tabs_wv, &mut next_tab_id, &browser_args, &state, &proxy, "yuukaa://home", false);
                            recalc_and_apply_bounds(&window, &shell_wv, &tabs_wv, &state, is_fullscreen);
                            push_shell_state(&shell_wv, &state);
                            webview_events::focus_webview(&shell_wv);
                            let _ = shell_wv.evaluate_script("window.__yuukaaFocusOmni && window.__yuukaaFocusOmni();");
                        }
                        ShortcutAction::NewIncognitoTab => {
                            menu_open = false;
                            webview_events::hide_popup(&suggest_win);
                            spawn_new_tab(&window, &mut web_ctx, &mut tabs_wv, &mut next_tab_id, &browser_args, &state, &proxy, "yuukaa://incognito", true);
                            recalc_and_apply_bounds(&window, &shell_wv, &tabs_wv, &state, is_fullscreen);
                            push_shell_state(&shell_wv, &state);
                        }
                        ShortcutAction::CloseTab => {
                            if let Some(id) = state.lock().ok().and_then(|s| s.active_tab_id) {
                                let m = serde_json::json!({ "type": "close_tab", "id": id }).to_string();
                                handle_ipc_message(None, &m, &window, &mut web_ctx, &shell_wv, &mut tabs_wv, &mut next_tab_id, &browser_args, &mut is_fullscreen, &state, &proxy);
                            }
                        }
                        ShortcutAction::ReopenClosedTab => {
                            let last = state.lock().ok().and_then(|mut s| s.closed_urls.pop());
                            if let Some(u) = last {
                                spawn_new_tab(&window, &mut web_ctx, &mut tabs_wv, &mut next_tab_id, &browser_args, &state, &proxy, &u, false);
                                recalc_and_apply_bounds(&window, &shell_wv, &tabs_wv, &state, is_fullscreen);
                                push_shell_state(&shell_wv, &state);
                            }
                        }
                        ShortcutAction::Reload | ShortcutAction::HardReload => {
                            if let Some(id) = state.lock().ok().and_then(|s| s.active_tab_id)
                                && let Some(wv) = tabs_wv.get(&id)
                            {
                                let _ = wv.reload();
                            }
                        }
                        ShortcutAction::FocusAddressBar => {
                            if !is_fullscreen {
                                webview_events::focus_webview(&shell_wv);
                                let _ = shell_wv.evaluate_script("window.__yuukaaFocusOmni && window.__yuukaaFocusOmni();");
                            }
                        }
                        ShortcutAction::CommandPalette => {
                            if !is_fullscreen {
                                menu_open = false;
                                webview_events::hide_popup(&suggest_win);
                                webview_events::focus_webview(&shell_wv);
                                let _ = shell_wv.evaluate_script("window.__yuukaaOpenPalette && window.__yuukaaOpenPalette();");
                            }
                        }
                        ShortcutAction::ToggleConsole => {
                            if let Ok(mut st) = state.lock() {
                                st.console_open = !st.console_open;
                            }
                            recalc_and_apply_bounds(&window, &shell_wv, &tabs_wv, &state, is_fullscreen);
                            push_shell_state(&shell_wv, &state);
                        }
                        ShortcutAction::OpenDevTools => {
                            if let Some(id) = state.lock().ok().and_then(|s| s.active_tab_id)
                                && let Some(wv) = tabs_wv.get(&id)
                            {
                                #[cfg(windows)]
                                wv.open_devtools();
                            }
                        }
                        ShortcutAction::ToggleFullscreen => {
                            let enter = !is_fullscreen;
                            if let Some(id) = state.lock().ok().and_then(|s| s.active_tab_id) {
                                let _ = proxy.send_event(UserEvent::HtmlFullscreen { tab_id: id, enter });
                            }
                        }
                        ShortcutAction::Escape => {
                            menu_open = false;
                            webview_events::hide_popup(&suggest_win);
                            if is_fullscreen
                                && let Some(id) = state.lock().ok().and_then(|s| s.active_tab_id)
                            {
                                if let Some(wv) = tabs_wv.get(&id) {
                                    let _ = wv.evaluate_script("document.fullscreenElement && document.exitFullscreen();");
                                }
                                let _ = proxy.send_event(UserEvent::HtmlFullscreen { tab_id: id, enter: false });
                            }
                        }
                        ShortcutAction::Back => {
                            if let Some(id) = state.lock().ok().and_then(|s| s.active_tab_id)
                                && let Some(wv) = tabs_wv.get(&id)
                            {
                                let _ = wv.evaluate_script("history.back();");
                            }
                        }
                        ShortcutAction::Forward => {
                            if let Some(id) = state.lock().ok().and_then(|s| s.active_tab_id)
                                && let Some(wv) = tabs_wv.get(&id)
                            {
                                let _ = wv.evaluate_script("history.forward();");
                            }
                        }
                        ShortcutAction::SwitchTab(idx) => {
                            let target_id = state.lock().ok().and_then(|s| s.tabs.get(idx).map(|t| t.id));
                            if let Some(id) = target_id {
                                let m = serde_json::json!({ "type": "switch_tab", "id": id }).to_string();
                                handle_ipc_message(None, &m, &window, &mut web_ctx, &shell_wv, &mut tabs_wv, &mut next_tab_id, &browser_args, &mut is_fullscreen, &state, &proxy);
                            }
                        }
                        ShortcutAction::FindInPage => {}
                    }
                }
                UserEvent::ExportSyncPath { path, passphrase } => {
                    let res = {
                        let st = state.lock().unwrap();
                        let bundle = SyncBundle {
                            exported_at: unix_now(),
                            config: st.config.clone(),
                            bookmarks: st.bookmarks.items.clone(),
                        };
                        sync::encrypt_bundle(&bundle, &passphrase)
                            .and_then(|bytes| fs::write(&path, bytes).map_err(|e| e.to_string()))
                    };
                    let msg = match res {
                        Ok(_) => "Bundle .yuukaa berhasil diekspor".to_string(),
                        Err(e) => format!("Gagal ekspor: {e}"),
                    };
                    let _ = proxy.send_event(UserEvent::SettingsToast(msg));
                }
                UserEvent::ImportSyncPath { path, passphrase } => {
                    let msg = match fs::read(&path).map_err(|e| e.to_string()).and_then(|b| sync::decrypt_bundle(&b, &passphrase)) {
                        Ok(bundle) => {
                            if let Ok(mut st) = state.lock() {
                                let en = bundle.config.adblock_enabled;
                                let allow = bundle.config.adblock_allowlist.clone();
                                st.config = bundle.config;
                                st.bookmarks.items = bundle.bookmarks;
                                st.adblock.set_enabled(en);
                                st.adblock.set_site_allowlist(&allow);
                                st.save_config();
                                st.save_bookmarks();
                            }
                            push_shell_state(&shell_wv, &state);
                            "Sinkronisasi .yuukaa berhasil diimpor".to_string()
                        }
                        Err(e) => format!("Gagal impor: {e}"),
                    };
                    let _ = proxy.send_event(UserEvent::SettingsToast(msg));
                }
                UserEvent::MemoryTick => {
                    let mut slept = 0usize;
                    let to_sleep: Vec<u64> = {
                        let Ok(mut st) = state.lock() else {
                            return;
                        };
                        let active = st.active_tab_id;
                        let timeout = Duration::from_secs(st.config.sleep_timeout_secs.max(60));
                        st.tabs
                            .iter_mut()
                            .filter(|t| Some(t.id) != active && t.lifecycle == TabLifecycle::Active && t.last_accessed.elapsed() >= timeout)
                            .map(|t| {
                                t.lifecycle = t.lifecycle.sleep();
                                slept += 1;
                                t.id
                            })
                            .collect()
                    };
                    for id in to_sleep {
                        if let Some(wv) = tabs_wv.get(&id) {
                            let _ = wv.load_url("about:blank");
                            #[cfg(windows)]
                            let _ = wv.set_memory_usage_level(MemoryUsageLevel::Low);
                        }
                    }
                    if slept > 0 {
                        let _ = proxy.send_event(UserEvent::StatusPill(format!("{slept} tab latar ditidurkan")));
                        push_shell_state(&shell_wv, &state);
                    }
                }
                UserEvent::TabIpc { tab_id, body } => {
                    handle_ipc_message(
                        Some(tab_id),
                        &body,
                        &window,
                        &mut web_ctx,
                        &shell_wv,
                        &mut tabs_wv,
                        &mut next_tab_id,
                        &browser_args,
                        &mut is_fullscreen,
                        &state,
                        &proxy,
                    );
                }
                UserEvent::ShellIpc(body) => {
                    handle_ipc_message(
                        None,
                        &body,
                        &window,
                        &mut web_ctx,
                        &shell_wv,
                        &mut tabs_wv,
                        &mut next_tab_id,
                        &browser_args,
                        &mut is_fullscreen,
                        &state,
                        &proxy,
                    );
                }
            },
            _ => {}
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn handle_ipc_message(
    from_tab: Option<u64>,
    body: &str,
    window: &tao::window::Window,
    web_ctx: &mut WebContext,
    shell_wv: &WebView,
    tabs_wv: &mut HashMap<u64, WebView>,
    next_id: &mut u64,
    browser_args: &str,
    is_fullscreen: &mut bool,
    state: &Arc<Mutex<AppState>>,
    proxy: &EventLoopProxy<UserEvent>,
) {
    let Ok(msg) = serde_json::from_str::<GenericMsg>(body) else {
        return;
    };

    match msg.kind.as_str() {
        "console" => {
            if let Some(tid) = from_tab {
                let lvl = msg.rest.get("level").and_then(|v| v.as_str()).unwrap_or("log");
                let text = msg.rest.get("message").and_then(|v| v.as_str()).unwrap_or("");
                let src = msg.rest.get("source").and_then(|v| v.as_str()).unwrap_or("page");
                if let Ok(mut st) = state.lock()
                    && let Some(t) = st.tabs.iter_mut().find(|x| x.id == tid)
                {
                    t.console.push(now_hms(), ConsoleLevel::from_str_lossy(lvl), text, src);
                }
                push_shell_state(shell_wv, state);
            }
        }
        "chrome_metrics" => {
            let layout_changed = if let Ok(mut st) = state.lock() {
                let old = st.chrome;
                st.chrome.header_h = msg.rest.get("header_h").and_then(|v| v.as_f64()).unwrap_or(st.chrome.header_h);
                st.chrome.sidebar_w = msg.rest.get("sidebar_w").and_then(|v| v.as_f64()).unwrap_or(st.chrome.sidebar_w);
                st.chrome.console_dock_right = msg.rest.get("console_dock_right").and_then(|v| v.as_bool()).unwrap_or(st.chrome.console_dock_right);
                st.chrome.console_size = msg.rest.get("console_size").and_then(|v| v.as_f64()).unwrap_or(st.chrome.console_size);
                st.chrome.omni_x = msg.rest.get("omni_x").and_then(|v| v.as_f64()).unwrap_or(st.chrome.omni_x);
                st.chrome.omni_y = msg.rest.get("omni_y").and_then(|v| v.as_f64()).unwrap_or(st.chrome.omni_y);
                st.chrome.omni_w = msg.rest.get("omni_w").and_then(|v| v.as_f64()).unwrap_or(st.chrome.omni_w);
                st.chrome.menu_x = msg.rest.get("menu_x").and_then(|v| v.as_f64()).unwrap_or(st.chrome.menu_x);
                st.chrome.menu_y = msg.rest.get("menu_y").and_then(|v| v.as_f64()).unwrap_or(st.chrome.menu_y);
                (old.header_h - st.chrome.header_h).abs() > 0.5
                    || (old.sidebar_w - st.chrome.sidebar_w).abs() > 0.5
                    || old.console_dock_right != st.chrome.console_dock_right
                    || (old.console_size - st.chrome.console_size).abs() > 0.5
            } else {
                false
            };
            if layout_changed {
                recalc_and_apply_bounds(window, shell_wv, tabs_wv, state, *is_fullscreen);
            }
        }
        "open_menu" => {
            let _ = proxy.send_event(UserEvent::OpenMenu);
        }
        "suggest_hide" => {
            let _ = proxy.send_event(UserEvent::SuggestHide);
        }
        "suggest_highlight" => {
            let idx = msg.rest.get("index").and_then(|v| v.as_i64()).unwrap_or(-1) as i32;
            let _ = proxy.send_event(UserEvent::SuggestHighlight(idx));
        }
        "overlay_state" => {
            let open = msg.rest.get("open").and_then(|v| v.as_bool()).unwrap_or(false);
            if let Ok(mut st) = state.lock() {
                st.overlay_open = open;
            }
            apply_tab_visibility_and_bounds(tabs_wv, state);
        }
        "navigate" => {
            if let Some(raw) = msg.rest.get("url").and_then(|v| v.as_str()) {
                let target_tab = from_tab.or_else(|| state.lock().ok().and_then(|s| s.active_tab_id));
                if let Some(tid) = target_tab {
                    let (resolved, incognito) = {
                        let st = state.lock().unwrap();
                        let inc = st.tabs.iter().find(|t| t.id == tid).is_some_and(|t| t.incognito);
                        (omnibox::resolve_input(raw, st.config.search_engine, st.config.https_only), inc)
                    };
                    let mapped = map_to_webview_url(resolved.as_url_str(), incognito);
                    if let Some(wv) = tabs_wv.get(&tid) {
                        let _ = wv.load_url(&mapped);
                    }
                    if let Ok(mut st) = state.lock()
                        && let Some(t) = st.tabs.iter_mut().find(|x| x.id == tid)
                    {
                        t.url = resolved.as_url_str().to_string();
                        t.last_accessed = Instant::now();
                    }
                    push_shell_state(shell_wv, state);
                }
            }
        }
        "new_tab" | "new_incognito" => {
            let inc = msg.kind == "new_incognito"
                || msg.rest.get("incognito").and_then(|v| v.as_bool()).unwrap_or(false);
            let url = if inc { "yuukaa://incognito" } else { "yuukaa://home" };
            spawn_new_tab(window, web_ctx, tabs_wv, next_id, browser_args, state, proxy, url, inc);
            push_shell_state(shell_wv, state);
        }
        "switch_tab" => {
            if let Some(id) = msg.rest.get("id").and_then(|v| v.as_u64()) {
                let wake_url = {
                    let Ok(mut st) = state.lock() else {
                        return;
                    };
                    st.active_tab_id = Some(id);
                    if let Some(t) = st.tabs.iter_mut().find(|x| x.id == id) {
                        t.last_accessed = Instant::now();
                        if t.lifecycle == TabLifecycle::Sleeping {
                            t.lifecycle = t.lifecycle.wake();
                            Some((t.url.clone(), t.incognito))
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                };
                if let Some((u, inc)) = wake_url
                    && let Some(wv) = tabs_wv.get(&id)
                {
                    #[cfg(windows)]
                    let _ = wv.set_memory_usage_level(MemoryUsageLevel::Normal);
                    let _ = wv.load_url(&map_to_webview_url(&u, inc));
                }
                apply_tab_visibility_and_bounds(tabs_wv, state);
                push_shell_state(shell_wv, state);
            }
        }
        "close_tab" => {
            if let Some(id) = msg.rest.get("id").and_then(|v| v.as_u64()) {
                let mut should_spawn_home = false;
                if let Ok(mut st) = state.lock() {
                    if let Some(pos) = st.tabs.iter().position(|t| t.id == id) {
                        let removed = st.tabs.remove(pos);
                        st.closed_urls.push(removed.url);
                    }
                    if st.tabs.is_empty() {
                        should_spawn_home = true;
                        st.active_tab_id = None;
                    } else if st.active_tab_id == Some(id) {
                        st.active_tab_id = st.tabs.last().map(|t| t.id);
                    }
                }
                tabs_wv.remove(&id);
                if should_spawn_home {
                    spawn_new_tab(window, web_ctx, tabs_wv, next_id, browser_args, state, proxy, "yuukaa://home", false);
                }
                apply_tab_visibility_and_bounds(tabs_wv, state);
                push_shell_state(shell_wv, state);
            }
        }
        "nav_back" => {
            if let Some(id) = state.lock().ok().and_then(|s| s.active_tab_id)
                && let Some(wv) = tabs_wv.get(&id)
            {
                let _ = wv.evaluate_script("history.back();");
            }
        }
        "nav_forward" => {
            if let Some(id) = state.lock().ok().and_then(|s| s.active_tab_id)
                && let Some(wv) = tabs_wv.get(&id)
            {
                let _ = wv.evaluate_script("history.forward();");
            }
        }
        "nav_reload" => {
            if let Some(id) = state.lock().ok().and_then(|s| s.active_tab_id)
                && let Some(wv) = tabs_wv.get(&id)
            {
                let _ = wv.reload();
            }
        }
        "toggle_bookmark" => {
            if let Ok(mut st) = state.lock()
                && let Some((title, raw_url)) = st
                    .tabs
                    .iter()
                    .find(|t| Some(t.id) == st.active_tab_id)
                    .map(|t| (t.title.clone(), t.url.clone()))
            {
                let u = prettify_url(&raw_url);
                if u.starts_with("http://") || u.starts_with("https://") {
                    if st.bookmarks.is_bookmarked(&u) {
                        st.bookmarks.remove_by_url(&u);
                    } else {
                        st.bookmarks.upsert(Bookmark::new(title, u, "All Bookmarks"));
                    }
                    st.save_bookmarks();
                }
            }
            push_shell_state(shell_wv, state);
        }
        "remove_bookmark" => {
            if let Some(u) = msg.rest.get("url").and_then(|v| v.as_str()) {
                if let Ok(mut st) = state.lock() {
                    st.bookmarks.remove_by_url(u);
                    st.save_bookmarks();
                }
                push_shell_state(shell_wv, state);
                if let Some(tid) = from_tab
                    && let Some(wv) = tabs_wv.get(&tid)
                {
                    let init = protocols::build_page_init(state, "bookmarks", None, None);
                    let _ = wv.evaluate_script(&format!("window.__yuukaaReceiveState && window.__yuukaaReceiveState({init});"));
                }
            }
        }
        "toggle_console" => {
            if let Ok(mut st) = state.lock() {
                st.console_open = !st.console_open;
            }
            push_shell_state(shell_wv, state);
        }
        "toggle_console_dock" => {
            if let Ok(mut st) = state.lock() {
                st.config.console_dock = match st.config.console_dock {
                    ConsoleDock::Bottom => ConsoleDock::Right,
                    ConsoleDock::Right => ConsoleDock::Bottom,
                };
                st.save_config();
            }
            push_shell_state(shell_wv, state);
        }
        "toggle_layout" => {
            if let Ok(mut st) = state.lock() {
                st.config.layout = match st.config.layout {
                    DesktopLayout::Horizontal => DesktopLayout::Vertical,
                    DesktopLayout::Vertical => DesktopLayout::Horizontal,
                };
                st.save_config();
            }
            push_shell_state(shell_wv, state);
        }
        "toggle_theme" => {
            let dark_now = if let Ok(mut st) = state.lock() {
                st.config.theme = match st.config.theme {
                    ThemeMode::System => ThemeMode::Light,
                    ThemeMode::Light => ThemeMode::Dark,
                    ThemeMode::Dark => ThemeMode::System,
                };
                st.save_config();
                is_dark(&st.config)
            } else {
                true
            };
            #[cfg(windows)]
            win_platform::apply_window_chrome(window.hwnd(), dark_now);
            push_shell_state(shell_wv, state);
            broadcast_internal_state(tabs_wv, state);
        }
        "toggle_eco" => {
            if let Ok(mut st) = state.lock() {
                st.config.eco_mode = !st.config.eco_mode;
                st.save_config();
            }
            push_shell_state(shell_wv, state);
        }
        "clear_console" => {
            if let Ok(mut st) = state.lock()
                && let Some(id) = st.active_tab_id
                && let Some(t) = st.tabs.iter_mut().find(|x| x.id == id)
            {
                t.console.clear();
            }
            push_shell_state(shell_wv, state);
        }
        "eval_js" => {
            if let Some(code) = msg.rest.get("code").and_then(|v| v.as_str())
                && let Some(id) = state.lock().ok().and_then(|s| s.active_tab_id)
                && let Some(wv) = tabs_wv.get(&id)
            {
                let js = serde_json::json!(code);
                let _ = wv.evaluate_script(&format!(
                    "window.__yuukaaEval ? window.__yuukaaEval({js}) : console.log(eval({js}));"
                ));
            }
        }
        "open_devtools" => {
            if let Some(id) = state.lock().ok().and_then(|s| s.active_tab_id)
                && let Some(wv) = tabs_wv.get(&id)
            {
                #[cfg(windows)]
                wv.open_devtools();
            }
        }
        "toggle_fullscreen" => {
            *is_fullscreen = !*is_fullscreen;
            window.set_fullscreen(if *is_fullscreen {
                Some(Fullscreen::Borderless(None))
            } else {
                None
            });
            apply_tab_visibility_and_bounds(tabs_wv, state);
        }
        "flush_ram" => {
            let to_sleep: Vec<u64> = {
                let Ok(mut st) = state.lock() else {
                    return;
                };
                let active = st.active_tab_id;
                st.tabs
                    .iter_mut()
                    .filter(|t| Some(t.id) != active && t.lifecycle == TabLifecycle::Active)
                    .map(|t| {
                        t.lifecycle = t.lifecycle.sleep();
                        t.id
                    })
                    .collect()
            };
            for id in to_sleep {
                if let Some(wv) = tabs_wv.get(&id) {
                    let _ = wv.load_url("about:blank");
                    #[cfg(windows)]
                    let _ = wv.set_memory_usage_level(MemoryUsageLevel::Low);
                }
            }
            push_shell_state(shell_wv, state);
        }
        "clear_data" | "clear_history" => {
            if let Ok(mut st) = state.lock() {
                st.history.clear();
                st.save_history();
            }
            push_shell_state(shell_wv, state);
            if let Some(tid) = from_tab
                && let Some(wv) = tabs_wv.get(&tid)
            {
                let init = protocols::build_page_init(state, "history", None, None);
                let _ = wv.evaluate_script(&format!("window.__yuukaaReceiveState && window.__yuukaaReceiveState({init});"));
            }
        }
        "toggle_allowlist" => {
            if let Some(domain) = msg.rest.get("domain").and_then(|v| v.as_str()) {
                if let Ok(mut st) = state.lock() {
                    st.adblock.toggle_site_allowlist(domain);
                    st.config.adblock_allowlist = st.adblock.allowlist();
                    st.save_config();
                }
                push_shell_state(shell_wv, state);
                if let Some(tid) = from_tab
                    && let Some(wv) = tabs_wv.get(&tid)
                {
                    let init = protocols::build_settings_init(state);
                    let _ = wv.evaluate_script(&format!("window.__yuukaaReceiveState && window.__yuukaaReceiveState({init});"));
                }
            }
        }
        "allow_once_and_go" => {
            if let Some(raw_url) = msg.rest.get("url").and_then(|v| v.as_str()) {
                if let Ok(parsed) = Url::parse(raw_url)
                    && let Some(host) = parsed.host_str()
                    && let Ok(mut st) = state.lock()
                {
                    st.adblock.toggle_site_allowlist(host);
                    st.config.adblock_allowlist = st.adblock.allowlist();
                    st.save_config();
                }
                if let Some(tid) = from_tab.or_else(|| state.lock().ok().and_then(|s| s.active_tab_id))
                    && let Some(wv) = tabs_wv.get(&tid)
                {
                    let _ = wv.load_url(raw_url);
                }
            }
        }
        "apply_preset" => {
            if let Some(p) = msg.rest.get("preset").and_then(|v| v.as_str()) {
                let preset = match p {
                    "strict" => PrivacyPreset::Strict,
                    "developer" => PrivacyPreset::Developer,
                    _ => PrivacyPreset::Standard,
                };
                if let Ok(mut st) = state.lock() {
                    st.config.apply_privacy_preset(preset);
                    let en = st.config.adblock_enabled;
                    st.adblock.set_enabled(en);
                    st.save_config();
                }
                push_shell_state(shell_wv, state);
            }
        }
        "update_setting" => {
            if let Some(key) = msg.rest.get("key").and_then(|v| v.as_str())
                && let Some(val) = msg.rest.get("value")
            {
                let mut theme_changed = None;
                if let Ok(mut st) = state.lock() {
                    match key {
                        "theme" => {
                            if let Some(raw) = val.as_str() {
                                st.config.theme = ThemeMode::from_id(raw);
                                theme_changed = Some(is_dark(&st.config));
                            }
                        }
                        "accent" => {
                            if let Some(s) = val.as_str() {
                                st.config.accent = serde_json::from_value(serde_json::json!(s))
                                    .unwrap_or(st.config.accent);
                            }
                        }
                        "layout" => {
                            st.config.layout = if val.as_str() == Some("vertical") {
                                DesktopLayout::Vertical
                            } else {
                                DesktopLayout::Horizontal
                            };
                        }
                        "console_dock" => {
                            st.config.console_dock = if val.as_str() == Some("right") {
                                ConsoleDock::Right
                            } else {
                                ConsoleDock::Bottom
                            };
                        }
                        "density" => {
                            if let Some(s) = val.as_str() {
                                st.config.density = serde_json::from_value(serde_json::json!(s))
                                    .unwrap_or(st.config.density);
                            }
                        }
                        "home_mode" => {
                            if let Some(s) = val.as_str() {
                                st.config.home_mode = serde_json::from_value(serde_json::json!(s))
                                    .unwrap_or(st.config.home_mode);
                            }
                        }
                        "eco_mode" => st.config.eco_mode = val.as_bool().unwrap_or(st.config.eco_mode),
                        "bg_image" => st.config.bg_image = val.as_str().unwrap_or("").to_string(),
                        "scratchpad" => st.config.scratchpad = val.as_str().unwrap_or("").to_string(),
                        "search_engine" => {
                            if let Some(s) = val.as_str() {
                                st.config.search_engine = SearchEngine::from_id(s);
                            }
                        }
                        "online_suggest_opt_in" => {
                            st.config.online_suggest_opt_in = val.as_bool().unwrap_or(false);
                        }
                        "dns_provider" => {
                            if let Some(s) = val.as_str() {
                                st.config.dns_provider = DnsProvider::from_id(s);
                            }
                        }
                        "custom_dns_url" => {
                            if let Some(s) = val.as_str() {
                                st.config.custom_dns_url = s.to_string();
                            }
                        }
                        "adblock_enabled" => {
                            let en = val.as_bool().unwrap_or(true);
                            st.config.adblock_enabled = en;
                            st.adblock.set_enabled(en);
                        }
                        "cosmetic_filter" => st.config.cosmetic_filter = val.as_bool().unwrap_or(true),
                        "strip_tracking_params" => {
                            st.config.strip_tracking_params = val.as_bool().unwrap_or(true);
                        }
                        "https_only" => st.config.https_only = val.as_bool().unwrap_or(true),
                        "anti_fingerprint" => {
                            st.config.anti_fingerprint = val.as_bool().unwrap_or(true);
                        }
                        "send_gpc_dnt" => st.config.send_gpc_dnt = val.as_bool().unwrap_or(true),
                        "save_history" => st.config.save_history = val.as_bool().unwrap_or(true),
                        "hardware_accel" => st.config.hardware_accel = val.as_bool().unwrap_or(true),
                        "sleep_timeout_secs" => {
                            st.config.sleep_timeout_secs = val.as_u64().unwrap_or(300).max(60);
                        }
                        _ => {}
                    }
                    st.save_config();
                }
                if let Some(d) = theme_changed {
                    #[cfg(windows)]
                    win_platform::apply_window_chrome(window.hwnd(), d);
                    let _ = d;
                }
                push_shell_state(shell_wv, state);
                broadcast_internal_state(tabs_wv, state);
            }
        }
        "save_bento_widgets" => {
            if let Some(val) = msg.rest.get("widgets")
                && let Ok(bw) = serde_json::from_value(val.clone())
                && let Ok(mut st) = state.lock()
            {
                st.config.bento_widgets = bw;
                st.save_config();
            }
            broadcast_internal_state(tabs_wv, state);
        }
        "suggest_query" => {
            let query = msg.rest.get("query").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let allow_inline = msg.rest.get("allow_inline").and_then(|v| v.as_bool()).unwrap_or(true);
            let (local, inline, opt_in) = {
                let st = state.lock().unwrap();
                let items = omnibox::offline_suggestions_with_shortcuts(
                    &query,
                    &st.config.shortcuts,
                    &st.bookmarks.items,
                    &st.history.entries,
                    st.config.search_engine,
                    7,
                );
                let inl = if allow_inline {
                    omnibox::inline_completion(&query, &st.config.shortcuts, &st.bookmarks.items, &st.history.entries)
                } else {
                    None
                };
                (items, inl, st.config.online_suggest_opt_in)
            };
            let _ = proxy.send_event(UserEvent::SuggestionsReady {
                query: query.clone(),
                items: local.clone(),
                inline: inline.clone(),
            });
            if opt_in && query.trim().len() >= 2 {
                let p = proxy.clone();
                thread::spawn(move || {
                    let online = omnibox::fetch_duckduckgo_suggestions_opt_in(&query, true);
                    if !online.is_empty() {
                        let mut merged = local;
                        for o in online {
                            if !merged.iter().any(|m| m.value.eq_ignore_ascii_case(&o.value)) {
                                merged.push(o);
                            }
                            if merged.len() >= 8 {
                                break;
                            }
                        }
                        let _ = p.send_event(UserEvent::SuggestionsReady {
                            query,
                            items: merged,
                            inline,
                        });
                    }
                });
            }
        }
        "save_shortcuts" => {
            if let Some(val) = msg.rest.get("shortcuts")
                && let Ok(sc) = serde_json::from_value(val.clone())
                && let Ok(mut st) = state.lock()
            {
                st.config.shortcuts = sc;
                st.save_config();
            }
        }
        "test_dns" => {
            let prov = DnsProvider::from_id(msg.rest.get("provider").and_then(|v| v.as_str()).unwrap_or("system"));
            let custom = msg.rest.get("custom_url").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let p = proxy.clone();
            thread::spawn(move || {
                let res = dns::test_doh_endpoint(prov, &custom);
                let _ = p.send_event(UserEvent::DnsResult(res));
            });
        }
        "gen_qr" => {
            let text = msg.rest.get("text").and_then(|v| v.as_str()).unwrap_or("");
            match yuukaa_core::qr::encode_qr_svg(text, "#111827", "#ffffff") {
                Ok(svg) => {
                    let _ = proxy.send_event(UserEvent::QrReady(svg));
                }
                Err(e) => {
                    let _ = proxy.send_event(UserEvent::SettingsToast(e));
                }
            }
        }
        "pick_download_dir" => {
            let init = state.lock().unwrap().config.download_path.clone();
            let p = proxy.clone();
            thread::spawn(move || {
                if let Some(dir) = win_platform::pick_folder(&init) {
                    let _ = p.send_event(UserEvent::PickedFolder(dir.to_string_lossy().to_string()));
                }
            });
        }
        "pick_bg" => {
            let p = proxy.clone();
            thread::spawn(move || {
                if let Some(file) = win_platform::pick_image_file() {
                    let _ = p.send_event(UserEvent::PickedBg(file.to_string_lossy().to_string()));
                }
            });
        }
        "export_sync" => {
            let passphrase = msg.rest.get("passphrase").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let p = proxy.clone();
            thread::spawn(move || {
                if let Some(file) = win_platform::pick_save_sync_file() {
                    let _ = p.send_event(UserEvent::ExportSyncPath {
                        path: file.to_string_lossy().to_string(),
                        passphrase,
                    });
                }
            });
        }
        "import_sync" => {
            let passphrase = msg.rest.get("passphrase").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let p = proxy.clone();
            thread::spawn(move || {
                if let Some(file) = win_platform::pick_open_sync_file() {
                    let _ = p.send_event(UserEvent::ImportSyncPath {
                        path: file.to_string_lossy().to_string(),
                        passphrase,
                    });
                }
            });
        }
        "dl_pause" => {
            if let Some(id) = msg.rest.get("id").and_then(|v| v.as_str())
                && let Ok(st) = state.lock()
                && let Some(h) = st.download_handles.get(id)
            {
                h.pause();
            }
        }
        "dl_resume" => {
            if let Some(id) = msg.rest.get("id").and_then(|v| v.as_str())
                && let Ok(st) = state.lock()
                && let Some(h) = st.download_handles.get(id)
            {
                h.resume();
            }
        }
        "dl_cancel" => {
            if let Some(id) = msg.rest.get("id").and_then(|v| v.as_str())
                && let Ok(st) = state.lock()
                && let Some(h) = st.download_handles.get(id)
            {
                h.cancel();
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn internal_urls_map_to_loadable_origin_and_prettify_back() {
        #[cfg(windows)]
        let expected_prefix = "http://yuukaa.localhost/";
        #[cfg(not(windows))]
        let expected_prefix = "yuukaa://localhost/";

        for (input, file, pretty) in [
            ("yuukaa://settings", "settings.html", "yuukaa://settings"),
            ("yuukaa://settings/", "settings.html", "yuukaa://settings"),
            ("yuukaa://bookmarks", "bookmarks.html", "yuukaa://bookmarks"),
            ("yuukaa://history", "history.html", "yuukaa://history"),
            ("yuukaa://downloads", "downloads.html", "yuukaa://downloads"),
            ("yuukaa://home", "home.html", "yuukaa://home"),
        ] {
            let mapped = map_to_webview_url(input, false);
            assert_eq!(mapped, format!("{expected_prefix}{file}"));
            assert_eq!(prettify_url(&mapped), pretty);
        }
        assert_eq!(
            map_to_webview_url("yuukaa://blocked?url=https://ads.example/", false),
            format!("{expected_prefix}blocked.html?url=https://ads.example/")
        );
    }
}
