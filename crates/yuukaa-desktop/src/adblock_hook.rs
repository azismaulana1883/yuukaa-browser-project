//! Real Chromium/WebView2 network-level AdBlock & Tracker interception.
//! Replaces the legacy Python CSS-only workaround with true request blocking.

#[cfg(windows)]
pub fn attach_adblock_filter(
    webview: &wry::WebView,
    tab_id: u64,
    adblock: std::sync::Arc<std::sync::Mutex<yuukaa_core::adblock::AdBlockEngine>>,
    pending_blocks: std::sync::Arc<std::sync::Mutex<Vec<(u64, String, String)>>>,
    sync_tx: std::sync::mpsc::SyncSender<()>,
) {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
    };
    use webview2_com::WebResourceRequestedEventHandler;
    use webview2_com::take_pwstr;
    use windows::core::{HSTRING, PWSTR};
    use wry::WebViewExtWindows;

    let core = webview.webview();
    let env = webview.environment();

    unsafe {
        let filter = HSTRING::from("*");
        let _ = core.AddWebResourceRequestedFilter(&filter, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL);

        let mut token = 0i64;
        let _ = core.add_WebResourceRequested(
            &WebResourceRequestedEventHandler::create(Box::new(move |sender, args| {
                let Some(args) = args else {
                    return Ok(());
                };
                let Ok(req) = args.Request() else {
                    return Ok(());
                };
                let mut uri_ptr = PWSTR::null();
                if req.Uri(&mut uri_ptr).is_err() || uri_ptr.is_null() {
                    return Ok(());
                }
                let uri = take_pwstr(uri_ptr);
                // Fast-skip non-network schemes and internal origins before touching any lock.
                if !(uri.starts_with("http://")
                    || uri.starts_with("https://")
                    || uri.starts_with("ws://")
                    || uri.starts_with("wss://"))
                    || uri.starts_with("http://yuukaa.")
                    || uri.starts_with("https://yuukaa.")
                {
                    return Ok(());
                }

                let page_url = sender.and_then(|s| {
                    let mut p = PWSTR::null();
                    if s.Source(&mut p).is_ok() && !p.is_null() {
                        Some(take_pwstr(p))
                    } else {
                        None
                    }
                });

                // Only lock AdBlockEngine here so heavy page bursts never contend on AppState/disk I/O.
                let blocked_evt = if let Ok(mut engine) = adblock.lock() {
                    engine.check_and_record(&uri, page_url.as_deref())
                } else {
                    None
                };

                if let Some(evt) = blocked_evt {
                    if let Ok(resp) = env.CreateWebResourceResponse(
                        None,
                        403,
                        &HSTRING::from("Blocked by Yuukaa Shield"),
                        &HSTRING::from("Content-Type: text/plain\r\nX-Yuukaa-Shield: blocked\r\n"),
                    ) {
                        let _ = args.SetResponse(&resp);
                    }
                    if let Ok(mut q) = pending_blocks.lock()
                        && q.len() < 256
                    {
                        q.push((tab_id, evt.domain, evt.reason));
                    }
                    let _ = sync_tx.try_send(());
                }
                Ok(())
            })),
            &mut token,
        );
    }
}

#[cfg(not(windows))]
pub fn attach_adblock_filter(
    _webview: &wry::WebView,
    _tab_id: u64,
    _adblock: std::sync::Arc<std::sync::Mutex<yuukaa_core::adblock::AdBlockEngine>>,
    _pending_blocks: std::sync::Arc<std::sync::Mutex<Vec<(u64, String, String)>>>,
    _sync_tx: std::sync::mpsc::SyncSender<()>,
) {}
