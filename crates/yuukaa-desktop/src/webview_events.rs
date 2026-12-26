//! Official WebView2 COM event hooks (no dangerous Win32 `WH_KEYBOARD_LL` hook):
//! - `add_AcceleratorKeyPressed` so `Ctrl+T`, `Ctrl+1..9`, `Ctrl+W`, `F11`, `F12`, `Esc`, etc.
//!   work reliably even when focus is inside YouTube or any website iframe.
//! - `add_ContainsFullScreenElementChanged` for native HTML5 video fullscreen enter/exit.
//! - Exact physical-pixel bounds placement (eliminates the 384px right blank strip at 125% DPI).
//! - `WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW` + `SW_SHOWNOACTIVATE` popup helper so typing in the
//!   top address bar NEVER loses keyboard focus after the first character!

#[cfg(windows)]
pub fn attach_accelerators(
    webview: &wry::WebView,
    proxy: tao::event_loop::EventLoopProxy<crate::UserEvent>,
) {
    use webview2_com::AcceleratorKeyPressedEventHandler;
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN, COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_MENU, VK_SHIFT};
    use wry::WebViewExtWindows;

    let ctrl = webview.controller();
    unsafe {
        let mut token = 0i64;
        let _ = ctrl.add_AcceleratorKeyPressed(
            &AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else {
                    return Ok(());
                };
                let mut kind = COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN;
                if args.KeyEventKind(&mut kind).is_err() {
                    return Ok(());
                }
                if kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN && kind != COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN {
                    return Ok(());
                }
                let mut vk = 0u32;
                if args.VirtualKey(&mut vk).is_err() {
                    return Ok(());
                }
                let is_ctrl = (GetKeyState(i32::from(VK_CONTROL.0)) as u16 & 0x8000) != 0;
                let is_shift = (GetKeyState(i32::from(VK_SHIFT.0)) as u16 & 0x8000) != 0;
                let is_alt = (GetKeyState(i32::from(VK_MENU.0)) as u16 & 0x8000) != 0;

                if let Some(action) = yuukaa_core::compat::parse_vk_shortcut(is_ctrl, is_shift, is_alt, vk) {
                    let should_handle = action != yuukaa_core::compat::ShortcutAction::Escape;
                    let _ = proxy.send_event(crate::UserEvent::Shortcut(action));
                    if should_handle {
                        let _ = args.SetHandled(true);
                    }
                }
                Ok(())
            })),
            &mut token,
        );
    }
}

#[cfg(windows)]
pub fn attach_fullscreen_handler(
    webview: &wry::WebView,
    tab_id: u64,
    proxy: tao::event_loop::EventLoopProxy<crate::UserEvent>,
) {
    use webview2_com::ContainsFullScreenElementChangedEventHandler;
    use windows::core::BOOL;
    use wry::WebViewExtWindows;

    let core = webview.webview();
    unsafe {
        let mut token = 0i64;
        let _ = core.add_ContainsFullScreenElementChanged(
            &ContainsFullScreenElementChangedEventHandler::create(Box::new(move |sender, _| {
                let Some(s) = sender else {
                    return Ok(());
                };
                let mut enter = BOOL(0);
                if s.ContainsFullScreenElement(&mut enter).is_ok() {
                    let _ = proxy.send_event(crate::UserEvent::HtmlFullscreen {
                        tab_id,
                        enter: enter.as_bool(),
                    });
                }
                Ok(())
            })),
            &mut token,
        );
    }
}

/// Sets WebView2 bounds in exact physical pixels derived from `window.inner_size()`.
/// Passing `PhysicalPosition` + `PhysicalSize` makes `wry::set_bounds()` skip DPI double-scaling.
#[cfg(windows)]
pub fn set_webview_rect_physical(webview: &wry::WebView, rect: yuukaa_core::compat::Rect) {
    use wry::WebViewExtWindows;

    let w = rect.width.max(1) as u32;
    let h = rect.height.max(1) as u32;
    let _ = webview.set_bounds(wry::Rect {
        position: tao::dpi::PhysicalPosition::new(rect.x, rect.y).into(),
        size: tao::dpi::PhysicalSize::new(w, h).into(),
    });
    unsafe {
        let _ = webview.controller().NotifyParentWindowPositionChanged();
    }
}

#[cfg(windows)]
pub fn focus_webview(webview: &wry::WebView) {
    use webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC;
    use wry::WebViewExtWindows;
    unsafe {
        let _ = webview
            .controller()
            .MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
    }
}

#[cfg(windows)]
pub fn set_shell_bounds_physical(shell_wv: &wry::WebView, width_px: u32, height_px: u32) {
    set_webview_rect_physical(
        shell_wv,
        yuukaa_core::compat::Rect {
            x: 0,
            y: 0,
            width: width_px.max(1) as i32,
            height: height_px.max(1) as i32,
        },
    );
}

/// Configures a popup HWND so it can NEVER activate or steal keyboard focus from `#omniInput`.
#[cfg(windows)]
pub fn apply_no_activate_popup_style(win: &tao::window::Window) {
    use std::ffi::c_void;
    use tao::platform::windows::WindowExtWindows;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GetWindowLongPtrW, SetWindowLongPtrW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    };

    let hwnd = HWND(win.hwnd() as *mut c_void);
    unsafe {
        let old = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let extra = (WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0) as isize;
        let _ = SetWindowLongPtrW(hwnd, GWL_EXSTYLE, old | extra);
    }
}

/// Positions and displays the suggestion/menu popup WITHOUT stealing keyboard focus.
/// Never calls `tao::Window::set_visible(true)` because `SW_SHOW` activates the HWND.
#[cfg(windows)]
pub fn show_popup_no_activate(win: &tao::window::Window, x: i32, y: i32, w: i32, h: i32) {
    use std::ffi::c_void;
    use tao::platform::windows::WindowExtWindows;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        HWND_TOPMOST, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_SHOWWINDOW, SetWindowPos, ShowWindow,
    };

    let hwnd = HWND(win.hwnd() as *mut c_void);
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            x,
            y,
            w.max(120),
            h.max(40),
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }
}

#[cfg(windows)]
pub fn hide_popup(win: &tao::window::Window) {
    use std::ffi::c_void;
    use tao::platform::windows::WindowExtWindows;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{SW_HIDE, ShowWindow};

    let hwnd = HWND(win.hwnd() as *mut c_void);
    unsafe {
        let _ = ShowWindow(hwnd, SW_HIDE);
    }
}

/// Reads website favicons directly from WebView2's Chromium cache to avoid third-party icon requests.
#[cfg(windows)]
pub fn attach_favicon_handler(
    webview: &wry::WebView,
    tab_id: u64,
    proxy: tao::event_loop::EventLoopProxy<crate::UserEvent>,
) {
    use base64::Engine;
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_FAVICON_IMAGE_FORMAT_PNG, ICoreWebView2_15,
    };
    use webview2_com::{FaviconChangedEventHandler, GetFaviconCompletedHandler};
    use windows::core::Interface;
    use wry::WebViewExtWindows;

    let Ok(wv15) = webview.webview().cast::<ICoreWebView2_15>() else {
        return;
    };
    unsafe {
        let mut token = 0i64;
        let _ = wv15.add_FaviconChanged(
            &FaviconChangedEventHandler::create(Box::new(move |sender, _| {
                let Some(wv) = sender.and_then(|s| s.cast::<ICoreWebView2_15>().ok()) else {
                    return Ok(());
                };
                let p = proxy.clone();
                let _ = wv.GetFavicon(
                    COREWEBVIEW2_FAVICON_IMAGE_FORMAT_PNG,
                    &GetFaviconCompletedHandler::create(Box::new(move |hr, stream| {
                        if hr.is_err() {
                            return Ok(());
                        }
                        let Some(stream) = stream else {
                            let _ = p.send_event(crate::UserEvent::TabFavicon {
                                tab_id,
                                favicon: None,
                            });
                            return Ok(());
                        };
                        let mut png = Vec::new();
                        let mut buf = [0u8; 4096];
                        loop {
                            let mut read = 0u32;
                            let r = stream.Read(buf.as_mut_ptr().cast(), buf.len() as u32, Some(&mut read));
                            if read == 0 {
                                break;
                            }
                            png.extend_from_slice(&buf[..read as usize]);
                            if png.len() > 65_536 || r.is_err() {
                                break;
                            }
                        }
                        let favicon = if png.is_empty() || png.len() > 65_536 {
                            None
                        } else {
                            let b64 = base64::engine::general_purpose::STANDARD.encode(&png);
                            Some(format!("data:image/png;base64,{b64}"))
                        };
                        let _ = p.send_event(crate::UserEvent::TabFavicon { tab_id, favicon });
                        Ok(())
                    })),
                );
                Ok(())
            })),
            &mut token,
        );
    }
}

#[cfg(not(windows))]
pub fn attach_accelerators(_w: &wry::WebView, _p: tao::event_loop::EventLoopProxy<crate::UserEvent>) {}
#[cfg(not(windows))]
pub fn attach_fullscreen_handler(_w: &wry::WebView, _id: u64, _p: tao::event_loop::EventLoopProxy<crate::UserEvent>) {}
#[cfg(not(windows))]
pub fn set_webview_rect_physical(_w: &wry::WebView, _r: yuukaa_core::compat::Rect) {}
#[cfg(not(windows))]
pub fn focus_webview(_w: &wry::WebView) {}
#[cfg(not(windows))]
pub fn set_shell_bounds_physical(_w: &wry::WebView, _wp: u32, _hp: u32) {}
#[cfg(not(windows))]
pub fn apply_no_activate_popup_style(_win: &tao::window::Window) {}
#[cfg(not(windows))]
pub fn show_popup_no_activate(_win: &tao::window::Window, _x: i32, _y: i32, _w: i32, _h: i32) {}
#[cfg(not(windows))]
pub fn hide_popup(_win: &tao::window::Window) {}
#[cfg(not(windows))]
pub fn attach_favicon_handler(
    _w: &wry::WebView,
    _id: u64,
    _p: tao::event_loop::EventLoopProxy<crate::UserEvent>,
) {}
