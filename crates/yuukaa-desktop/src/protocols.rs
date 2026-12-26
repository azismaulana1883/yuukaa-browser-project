//! Custom `yuukaa://` protocol serving zero-tracker, zero-CDN embedded UI assets.

use std::borrow::Cow;
use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};

use base64::Engine;
use http::Response;
use yuukaa_core::theme::ThemeMode;

use crate::AppState;

const TOKENS_CSS: &str = include_str!("../../../assets/ui/tokens.css");
const SHELL_HTML: &str = include_str!("../../../assets/ui/shell.html");
const HOME_HTML: &str = include_str!("../../../assets/ui/home.html");
const SETTINGS_HTML: &str = include_str!("../../../assets/ui/settings.html");
const PAGES_HTML: &str = include_str!("../../../assets/ui/pages.html");
const SUGGEST_HTML: &str = include_str!("../../../assets/ui/suggest.html");
const VENDOR_GSAP_JS: &str = include_str!("../../../assets/ui/vendor/gsap.min.js");
const VENDOR_MOTION_JS: &str = include_str!("../../../assets/ui/vendor/motion.min.js");
const VENDOR_LENIS_JS: &str = include_str!("../../../assets/ui/vendor/lenis.min.js");

const MAX_WALLPAPER_BYTES: u64 = 6 * 1024 * 1024;

pub fn handle_yuukaa_protocol(
    uri_str: &str,
    incognito: bool,
    state: &Arc<Mutex<AppState>>,
) -> Response<Cow<'static, [u8]>> {
    let path = uri_str
        .split(['?', '#'])
        .next()
        .unwrap_or(uri_str)
        .trim_start_matches("yuukaa://")
        .trim_start_matches("http://yuukaa.")
        .trim_start_matches("https://yuukaa.")
        .trim_start_matches("localhost/")
        .trim_start_matches('/');

    match path {
        "tokens.css" => response("text/css; charset=utf-8", Cow::Borrowed(TOKENS_CSS.as_bytes())),
        "vendor/gsap.min.js" => response("application/javascript; charset=utf-8", Cow::Borrowed(VENDOR_GSAP_JS.as_bytes())),
        "vendor/motion.min.js" => response("application/javascript; charset=utf-8", Cow::Borrowed(VENDOR_MOTION_JS.as_bytes())),
        "vendor/lenis.min.js" => response("application/javascript; charset=utf-8", Cow::Borrowed(VENDOR_LENIS_JS.as_bytes())),
        "shell.html" | "shell" => {
            response("text/html; charset=utf-8", Cow::Borrowed(SHELL_HTML.as_bytes()))
        }
        "suggest.html" | "suggest" => {
            response("text/html; charset=utf-8", Cow::Borrowed(SUGGEST_HTML.as_bytes()))
        }
        "home.html" | "home" | "" | "incognito" => {
            let init = build_home_init(state, incognito || path == "incognito");
            let html = inject_init(HOME_HTML, &init);
            response("text/html; charset=utf-8", Cow::Owned(html.into_bytes()))
        }
        "settings.html" | "settings" => {
            let init = build_settings_init(state);
            let html = inject_init(SETTINGS_HTML, &init);
            response("text/html; charset=utf-8", Cow::Owned(html.into_bytes()))
        }
        "bookmarks.html" | "bookmarks" => {
            let init = build_page_init(state, "bookmarks", None, None);
            response("text/html; charset=utf-8", Cow::Owned(inject_init(PAGES_HTML, &init).into_bytes()))
        }
        "history.html" | "history" => {
            let init = build_page_init(state, "history", None, None);
            response("text/html; charset=utf-8", Cow::Owned(inject_init(PAGES_HTML, &init).into_bytes()))
        }
        "downloads.html" | "downloads" => {
            let init = build_page_init(state, "downloads", None, None);
            response("text/html; charset=utf-8", Cow::Owned(inject_init(PAGES_HTML, &init).into_bytes()))
        }
        "blocked.html" | "blocked" => {
            let blocked_url = query_param(uri_str, "url");
            let reason = query_param(uri_str, "reason");
            let init = build_page_init(state, "blocked", blocked_url, reason);
            response("text/html; charset=utf-8", Cow::Owned(inject_init(PAGES_HTML, &init).into_bytes()))
        }
        _ => {
            let init = build_home_init(state, incognito);
            response("text/html; charset=utf-8", Cow::Owned(inject_init(HOME_HTML, &init).into_bytes()))
        }
    }
}

fn response(content_type: &'static str, body: Cow<'static, [u8]>) -> Response<Cow<'static, [u8]>> {
    Response::builder()
        .status(200)
        .header("Content-Type", content_type)
        .header("Cache-Control", "no-store")
        .body(body)
        .unwrap_or_else(|_| Response::new(Cow::Borrowed(b"")))
}

fn inject_init(html: &str, init_json: &str) -> String {
    // Prevent config/bookmark text containing `</script>` from closing the inline tag early.
    let safe_json = init_json.replace("</", "<\\/");
    let script = format!("<script>window.__YUUKAA_INIT__ = {safe_json};</script>\n</head>");
    html.replace("</head>", &script)
}

fn effective_theme_str(mode: ThemeMode) -> &'static str {
    let sys_dark = crate::win_platform::detect_system_dark_mode();
    if mode.resolve_dark(sys_dark) {
        "dark"
    } else {
        "light"
    }
}

fn load_wallpaper_data_url(path: &str) -> String {
    if path.trim().is_empty() {
        return String::new();
    }
    let p = Path::new(path);
    let Ok(meta) = fs::metadata(p) else {
        return String::new();
    };
    if meta.len() > MAX_WALLPAPER_BYTES {
        return String::new();
    }
    let Ok(bytes) = fs::read(p) else {
        return String::new();
    };
    let mime = match p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase().as_str() {
        "png" => "image/png",
        "webp" => "image/webp",
        _ => "image/jpeg",
    };
    let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
    format!("data:{mime};base64,{encoded}")
}

pub fn build_home_init(state: &Arc<Mutex<AppState>>, incognito: bool) -> String {
    let st = state.lock().unwrap();
    let adblock_arc = Arc::clone(&st.adblock);
    let bg_data_url = if incognito {
        String::new()
    } else {
        load_wallpaper_data_url(&st.config.bg_image)
    };
    let mut val = serde_json::json!({
        "theme_mode": st.config.theme.id(),
        "effective_theme": effective_theme_str(st.config.theme),
        "accent": st.config.accent.id(),
        "custom_accent": st.config.custom_accent,
        "home_mode": st.config.home_mode,
        "density": st.config.density,
        "search_engine": st.config.search_engine.id(),
        "online_suggest_opt_in": st.config.online_suggest_opt_in,
        "dns_label": st.config.dns_provider.label(),
        "incognito": incognito,
        "strip_tracking_params": st.config.strip_tracking_params,
        "privacy_preset": st.config.privacy_preset.label(),
        "scratchpad": if incognito { "" } else { &st.config.scratchpad },
        "bg_data_url": bg_data_url,
        "shortcuts": st.config.shortcuts,
        "bookmarks": st.bookmarks.items,
        "history": st.history.entries.iter().take(40).collect::<Vec<_>>(),
        "bento_widgets": st.config.bento_widgets,
    });
    drop(st);
    if let Some(obj) = val.as_object_mut()
        && let Ok(ab) = adblock_arc.lock()
    {
        obj.insert("rule_count".to_string(), serde_json::json!(ab.rule_count()));
        obj.insert("blocked_count".to_string(), serde_json::json!(ab.total_blocked()));
        obj.insert("recent_blocks".to_string(), serde_json::json!(ab.recent_blocks()));
    }
    val.to_string()
}

pub fn build_settings_init(state: &Arc<Mutex<AppState>>) -> String {
    let st = state.lock().unwrap();
    let adblock_arc = Arc::clone(&st.adblock);
    let mut val = serde_json::to_value(&st.config).unwrap_or_else(|_| serde_json::json!({}));
    if let Some(obj) = val.as_object_mut() {
        obj.insert("theme_mode".to_string(), serde_json::json!(st.config.theme.id()));
        obj.insert("effective_theme".to_string(), serde_json::json!(effective_theme_str(st.config.theme)));
        obj.insert("version".to_string(), serde_json::json!(yuukaa_core::APP_VERSION));
        obj.insert(
            "visual_tier".to_string(),
            serde_json::json!(crate::win_platform::visual_tier_label()),
        );
    }
    drop(st);
    if let Some(obj) = val.as_object_mut()
        && let Ok(ab) = adblock_arc.lock()
    {
        obj.insert("rule_count".to_string(), serde_json::json!(ab.rule_count()));
        obj.insert("adblock_allowlist".to_string(), serde_json::json!(ab.allowlist()));
    }
    val.to_string()
}

pub fn build_page_init(
    state: &Arc<Mutex<AppState>>,
    page: &str,
    blocked_url: Option<String>,
    reason: Option<String>,
) -> String {
    let st = state.lock().unwrap();
    let downloads = st.downloads.lock().map(|d| d.clone()).unwrap_or_default();
    serde_json::json!({
        "page": page,
        "theme_mode": st.config.theme.id(),
        "effective_theme": effective_theme_str(st.config.theme),
        "accent": st.config.accent.id(),
        "bookmarks": st.bookmarks.items,
        "history": st.history.entries,
        "downloads": downloads,
        "blocked_url": blocked_url,
        "reason": reason,
    })
    .to_string()
}

fn query_param(uri: &str, key: &str) -> Option<String> {
    let q = uri.split('?').nth(1)?.split('#').next()?;
    for pair in q.split('&') {
        let mut it = pair.splitn(2, '=');
        if it.next()? == key {
            let val = it.next().unwrap_or("");
            return Some(
                percent_decode_simple(val),
            );
        }
    }
    None
}

fn percent_decode_simple(s: &str) -> String {
    let mut out = Vec::with_capacity(s.len());
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len()
            && let (Some(h), Some(l)) = (hex_val(b[i + 1]), hex_val(b[i + 2]))
        {
            out.push((h << 4) | l);
            i += 3;
            continue;
        }
        out.push(if b[i] == b'+' { b' ' } else { b[i] });
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn hex_val(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn internal_protocol_routes_render_expected_pages() {
        let state = Arc::new(Mutex::new(AppState::load()));
        for (uri, needle) in [
            ("http://yuukaa.localhost/settings.html", "<title>Setelan — Yuukaa Browser</title>"),
            ("yuukaa://localhost/settings.html", "window.__YUUKAA_INIT__"),
            ("http://yuukaa.localhost/bookmarks.html", "\"page\":\"bookmarks\""),
            ("http://yuukaa.localhost/history.html", "\"page\":\"history\""),
            ("http://yuukaa.localhost/downloads.html", "\"page\":\"downloads\""),
        ] {
            let resp = handle_yuukaa_protocol(uri, false, &state);
            assert_eq!(resp.status(), 200, "unexpected status for {uri}");
            let body = std::str::from_utf8(resp.body()).unwrap();
            assert!(body.contains(needle), "{uri} missing `{needle}`");
        }
    }
}
