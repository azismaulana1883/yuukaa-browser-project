//! JNI bridge exposing `yuukaa-core` to Yuukaa Browser Android (Kotlin + Jetpack Compose).
//! All functions are panic-safe so Rust errors never abort the Android process.

use std::sync::{Mutex, OnceLock};

use jni::JNIEnv;
use jni::objects::{JClass, JString};
use jni::sys::{jboolean, jint, jstring, JNI_FALSE, JNI_TRUE};
use yuukaa_core::adblock::AdBlockEngine;
use yuukaa_core::dns::{self, DnsProvider};
use yuukaa_core::downloads;
use yuukaa_core::omnibox::{self, SearchEngine};
use yuukaa_core::privacy;
use yuukaa_core::qr;
use yuukaa_core::shims;

fn adblock_state() -> &'static Mutex<AdBlockEngine> {
    static ENGINE: OnceLock<Mutex<AdBlockEngine>> = OnceLock::new();
    ENGINE.get_or_init(|| Mutex::new(yuukaa_core::bundled_adblock()))
}

fn read_jstring(env: &mut JNIEnv, s: &JString) -> String {
    env.get_string(s)
        .map(|js| js.into())
        .unwrap_or_default()
}

fn out_jstring(env: &mut JNIEnv, s: &str) -> jstring {
    env.new_string(s)
        .map(|js| js.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_yuukaa_browser_core_YuukaaCore_nativeGetVersion<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> jstring {
    out_jstring(&mut env, yuukaa_core::APP_VERSION)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_yuukaa_browser_core_YuukaaCore_nativeRuleCount(
    _env: JNIEnv,
    _class: JClass,
) -> jint {
    adblock_state()
        .lock()
        .map(|e| e.rule_count() as jint)
        .unwrap_or(0)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_yuukaa_browser_core_YuukaaCore_nativeSetAdBlockEnabled(
    _env: JNIEnv,
    _class: JClass,
    enabled: jboolean,
) {
    if let Ok(mut e) = adblock_state().lock() {
        e.set_enabled(enabled == JNI_TRUE);
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_yuukaa_browser_core_YuukaaCore_nativeToggleAllowlist<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    domain: JString<'local>,
) -> jboolean {
    let d = read_jstring(&mut env, &domain);
    let added = adblock_state()
        .lock()
        .map(|mut e| e.toggle_site_allowlist(&d))
        .unwrap_or(false);
    if added { JNI_TRUE } else { JNI_FALSE }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_yuukaa_browser_core_YuukaaCore_nativeIsAllowlisted<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    domain: JString<'local>,
) -> jboolean {
    let d = read_jstring(&mut env, &domain);
    let yes = adblock_state()
        .lock()
        .map(|e| e.is_site_allowlisted(&d))
        .unwrap_or(false);
    if yes { JNI_TRUE } else { JNI_FALSE }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_yuukaa_browser_core_YuukaaCore_nativeCheckAndRecordBlock<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    request_url: JString<'local>,
    page_url: JString<'local>,
) -> jstring {
    let req = read_jstring(&mut env, &request_url);
    let page = read_jstring(&mut env, &page_url);
    let page_opt = if page.is_empty() { None } else { Some(page.as_str()) };
    let evt_json = adblock_state()
        .lock()
        .ok()
        .and_then(|mut e| e.check_and_record(&req, page_opt))
        .and_then(|evt| serde_json::to_string(&evt).ok())
        .unwrap_or_default();
    out_jstring(&mut env, &evt_json)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_yuukaa_browser_core_YuukaaCore_nativeGetRecentBlocksJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> jstring {
    let json = adblock_state()
        .lock()
        .ok()
        .and_then(|e| serde_json::to_string(&e.recent_blocks()).ok())
        .unwrap_or_else(|| "[]".to_string());
    out_jstring(&mut env, &json)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_yuukaa_browser_core_YuukaaCore_nativeResolveInput<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    input: JString<'local>,
    engine_id: JString<'local>,
    https_only: jboolean,
) -> jstring {
    let raw = read_jstring(&mut env, &input);
    let eng = SearchEngine::from_id(&read_jstring(&mut env, &engine_id));
    let target = omnibox::resolve_input(&raw, eng, https_only == JNI_TRUE);
    out_jstring(&mut env, target.as_url_str())
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_yuukaa_browser_core_YuukaaCore_nativeStripTrackingParams<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    raw_url: JString<'local>,
) -> jstring {
    let raw = read_jstring(&mut env, &raw_url);
    let (clean, removed) = privacy::strip_tracking_params(&raw);
    let json = serde_json::json!({ "url": clean, "removed": removed }).to_string();
    out_jstring(&mut env, &json)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_yuukaa_browser_core_YuukaaCore_nativeTestDoh<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    provider_id: JString<'local>,
    custom_url: JString<'local>,
) -> jstring {
    let prov = DnsProvider::from_id(&read_jstring(&mut env, &provider_id));
    let custom = read_jstring(&mut env, &custom_url);
    let res = dns::test_doh_endpoint(prov, &custom);
    let json = serde_json::to_string(&res).unwrap_or_default();
    out_jstring(&mut env, &json)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_yuukaa_browser_core_YuukaaCore_nativeValidateDohUrl<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    raw_url: JString<'local>,
) -> jstring {
    let raw = read_jstring(&mut env, &raw_url);
    match dns::validate_doh_url(&raw) {
        Ok(_) => out_jstring(&mut env, "ok"),
        Err(e) => out_jstring(&mut env, &e),
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_yuukaa_browser_core_YuukaaCore_nativeGenerateQrSvg<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    text: JString<'local>,
    fg: JString<'local>,
    bg: JString<'local>,
) -> jstring {
    let t = read_jstring(&mut env, &text);
    let f = read_jstring(&mut env, &fg);
    let b = read_jstring(&mut env, &bg);
    let svg = qr::encode_qr_svg(&t, &f, &b).unwrap_or_default();
    out_jstring(&mut env, &svg)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_yuukaa_browser_core_YuukaaCore_nativeSanitizeFilename<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    name: JString<'local>,
) -> jstring {
    let s = read_jstring(&mut env, &name);
    out_jstring(&mut env, &downloads::sanitize_filename(&s))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_yuukaa_browser_core_YuukaaCore_nativeIsDownloadUrl<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    url: JString<'local>,
) -> jboolean {
    let s = read_jstring(&mut env, &url);
    if downloads::is_download_url(&s) { JNI_TRUE } else { JNI_FALSE }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_yuukaa_browser_core_YuukaaCore_nativeConsoleBridgeJs<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> jstring {
    out_jstring(&mut env, shims::CONSOLE_BRIDGE_JS)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_yuukaa_browser_core_YuukaaCore_nativeCosmeticJs<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> jstring {
    out_jstring(&mut env, shims::COSMETIC_JS)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_yuukaa_browser_core_YuukaaCore_nativePrivacyShieldJs<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> jstring {
    out_jstring(&mut env, shims::PRIVACY_SHIELD_JS)
}
