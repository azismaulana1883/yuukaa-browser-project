//! Real Chromium/WebView2 network-level AdBlock & Tracker interception.
//! Replaces the legacy Python CSS-only workaround with true request blocking.

#[cfg(windows)]
pub fn attach_adblock_filter(
    webview: &wry::WebView,
    tab_id: u64,
    state: std::sync::Arc<std::sync::Mutex<crate::AppState>>,
    proxy: tao::event_loop::EventLoopProxy<crate::UserEvent>,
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
                if uri.starts_with("http://yuukaa.") || uri.starts_with("https://yuukaa.") || uri.starts_with("yuukaa://") {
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

                let blocked_evt = if let Ok(mut st) = state.lock() {
                    st.adblock.check_and_record(&uri, page_url.as_deref())
                } else {
                    None
                };

                if let Some(evt) = blocked_evt {
                    if let Ok(mut st) = state.lock() {
                        let ts = crate::now_hms();
                        if let Some(tab) = st.tabs.iter_mut().find(|t| t.id == tab_id) {
                            tab.console.push(
                                ts,
                                yuukaa_core::console::ConsoleLevel::Blocked,
                                format!("Blocked {} ({})", evt.domain, evt.reason),
                                "shield",
                            );
                        }
                    }
                    let _ = proxy.send_event(crate::UserEvent::SyncShell);
                    if let Ok(resp) = env.CreateWebResourceResponse(
                        None,
                        403,
                        &HSTRING::from("Blocked by Yuukaa Shield"),
                        &HSTRING::from("Content-Type: text/plain\r\nX-Yuukaa-Shield: blocked\r\n"),
                    ) {
                        let _ = args.SetResponse(&resp);
                    }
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
    _state: std::sync::Arc<std::sync::Mutex<crate::AppState>>,
    _proxy: tao::event_loop::EventLoopProxy<crate::UserEvent>,
) {
}
