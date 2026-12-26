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
const POPUP_PREV_PROC_PROP: windows::core::PCWSTR = windows::core::w!("yuukaa_popup_prev_proc");

#[cfg(windows)]
unsafe extern "system" fn popup_wndproc(
    hwnd: windows::Win32::Foundation::HWND,
    msg: u32,
    wparam: windows::Win32::Foundation::WPARAM,
    lparam: windows::Win32::Foundation::LPARAM,
) -> windows::Win32::Foundation::LRESULT {
    use windows::Win32::Foundation::{HANDLE, LRESULT};
    use windows::Win32::UI::WindowsAndMessaging::{
        CallWindowProcW, DefWindowProcW, GetPropW, RemovePropW, WM_NCCALCSIZE, WM_NCDESTROY,
        WNDPROC,
    };

    // Returning 0 for WM_NCCALCSIZE bypasses tao's default 8px border inset on frameless popups.
    if msg == WM_NCCALCSIZE && wparam.0 != 0 {
        return LRESULT(0);
    }

    let prev_handle = unsafe { GetPropW(hwnd, POPUP_PREV_PROC_PROP) };
    if msg == WM_NCDESTROY && !prev_handle.0.is_null() {
        let _ = unsafe { RemovePropW(hwnd, POPUP_PREV_PROC_PROP) };
    }
    if !prev_handle.0.is_null() {
        let prev_fn: WNDPROC = unsafe { std::mem::transmute(prev_handle.0) };
        unsafe { CallWindowProcW(prev_fn, hwnd, msg, wparam, lparam) }
    } else {
        let _: HANDLE = prev_handle;
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }
}

#[cfg(windows)]
pub fn apply_no_activate_popup_style(win: &tao::window::Window) {
    use std::ffi::c_void;
    use tao::platform::windows::WindowExtWindows;
    use windows::Win32::Foundation::{HANDLE, HWND};
    use windows::Win32::Graphics::Dwm::{DWMWA_BORDER_COLOR, DwmSetWindowAttribute};
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GWL_STYLE, GWLP_WNDPROC, GetPropW, GetWindowLongPtrW, SWP_FRAMECHANGED,
        SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SetPropW, SetWindowLongPtrW,
        SetWindowPos, WS_BORDER, WS_CAPTION, WS_DLGFRAME, WS_EX_APPWINDOW, WS_EX_NOACTIVATE,
        WS_EX_TOOLWINDOW, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU, WS_THICKFRAME,
    };

    let hwnd = HWND(win.hwnd() as *mut c_void);
    unsafe {
        if GetPropW(hwnd, POPUP_PREV_PROC_PROP).0.is_null() {
            let prev = SetWindowLongPtrW(hwnd, GWLP_WNDPROC, popup_wndproc as *const () as isize);
            if prev != 0 {
                let _ = SetPropW(hwnd, POPUP_PREV_PROC_PROP, Some(HANDLE(prev as *mut c_void)));
            }
        }

        let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        let clear = (WS_THICKFRAME.0
            | WS_CAPTION.0
            | WS_BORDER.0
            | WS_DLGFRAME.0
            | WS_SYSMENU.0
            | WS_MINIMIZEBOX.0
            | WS_MAXIMIZEBOX.0) as isize;
        let _ = SetWindowLongPtrW(hwnd, GWL_STYLE, (style & !clear) | (WS_POPUP.0 as isize));

        let old = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let extra = (WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0) as isize;
        let _ = SetWindowLongPtrW(hwnd, GWL_EXSTYLE, (old & !(WS_EX_APPWINDOW.0 as isize)) | extra);

        // Flush cached non-client frame metrics so Windows drops the 8px resize border immediately.
        let _ = SetWindowPos(
            hwnd,
            None,
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
        let no_border: u32 = 0xFFFFFFFE;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &no_border as *const u32 as *const c_void,
            std::mem::size_of::<u32>() as u32,
        );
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

#[cfg(windows)]
pub fn is_cursor_in_window(win: &tao::window::Window) -> bool {
    use std::ffi::c_void;
    use tao::platform::windows::WindowExtWindows;
    use windows::Win32::Foundation::{HWND, POINT, RECT};
    use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, GetWindowRect, IsWindowVisible};

    let hwnd = HWND(win.hwnd() as *mut c_void);
    unsafe {
        if !IsWindowVisible(hwnd).as_bool() {
            return false;
        }
        let mut pt = POINT::default();
        let mut rc = RECT::default();
        if GetCursorPos(&mut pt).is_ok() && GetWindowRect(hwnd, &mut rc).is_ok() {
            return pt.x >= rc.left && pt.x < rc.right && pt.y >= rc.top && pt.y < rc.bottom;
        }
    }
    false
}

#[cfg(windows)]
pub fn attach_navigation_sync(
    webview: &wry::WebView,
    tab_id: u64,
    proxy: tao::event_loop::EventLoopProxy<crate::UserEvent>,
) {
    use webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_PROCESS_FAILED_KIND;
    use webview2_com::{
        HistoryChangedEventHandler, ProcessFailedEventHandler, SourceChangedEventHandler,
        take_pwstr,
    };
    use windows::core::PWSTR;
    use wry::WebViewExtWindows;

    let core = webview.webview();
    unsafe {
        // SourceChanged + HistoryChanged catch SPA pushState/replaceState/popstate and HTTP redirects
        // that wry's NavigationStarting callback never sees.
        let mut src_token = 0i64;
        let p_src = proxy.clone();
        let _ = core.add_SourceChanged(
            &SourceChangedEventHandler::create(Box::new(move |sender, _| {
                let Some(s) = sender else {
                    return Ok(());
                };
                let mut uri_ptr = PWSTR::null();
                if s.Source(&mut uri_ptr).is_ok() && !uri_ptr.is_null() {
                    let uri = take_pwstr(uri_ptr);
                    if !uri.is_empty() && uri != "about:blank" {
                        let _ = p_src.send_event(crate::UserEvent::TabUrlChanged { tab_id, url: uri });
                    }
                }
                Ok(())
            })),
            &mut src_token,
        );

        let mut hist_token = 0i64;
        let p_hist = proxy.clone();
        let _ = core.add_HistoryChanged(
            &HistoryChangedEventHandler::create(Box::new(move |sender, _| {
                let Some(s) = sender else {
                    return Ok(());
                };
                let mut uri_ptr = PWSTR::null();
                if s.Source(&mut uri_ptr).is_ok() && !uri_ptr.is_null() {
                    let uri = take_pwstr(uri_ptr);
                    if !uri.is_empty() && uri != "about:blank" {
                        let _ = p_hist.send_event(crate::UserEvent::TabUrlChanged { tab_id, url: uri });
                    }
                }
                Ok(())
            })),
            &mut hist_token,
        );

        let mut fail_token = 0i64;
        let _ = core.add_ProcessFailed(
            &ProcessFailedEventHandler::create(Box::new(move |_, args| {
                if let Some(args) = args {
                    let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND(0);
                    if args.ProcessFailedKind(&mut kind).is_ok() {
                        let _ = proxy.send_event(crate::UserEvent::TabProcessFailed {
                            tab_id,
                            kind: kind.0,
                        });
                    }
                }
                Ok(())
            })),
            &mut fail_token,
        );
    }
}

/// Ensures sibling child WebView2 container HWNDs use `WS_CLIPSIBLINGS` and keeps the
/// active tab above the full-window shell WebView so repainting chrome never occludes video/scroll.
#[cfg(windows)]
pub fn configure_child_webview_window(webview: &wry::WebView, bring_to_top: bool) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_STYLE, GetWindowLongPtrW, HWND_TOP, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
        SetWindowLongPtrW, SetWindowPos, WS_CLIPSIBLINGS,
    };
    use wry::WebViewExtWindows;

    let mut hwnd = HWND::default();
    unsafe {
        if webview.controller().ParentWindow(&mut hwnd).is_ok() && !hwnd.0.is_null() {
            let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
            let clip = WS_CLIPSIBLINGS.0 as isize;
            if (style & clip) == 0 {
                let _ = SetWindowLongPtrW(hwnd, GWL_STYLE, style | clip);
            }
            if bring_to_top {
                let _ = SetWindowPos(
                    hwnd,
                    Some(HWND_TOP),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
        }
    }
}

#[cfg(windows)]
pub fn notify_position_changed(webview: &wry::WebView) {
    use wry::WebViewExtWindows;
    unsafe {
        let _ = webview.controller().NotifyParentWindowPositionChanged();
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

#[cfg(windows)]
pub fn open_find_in_page(webview: &wry::WebView) {
    use webview2_com::FindStartCompletedHandler;
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2Environment15, ICoreWebView2_28,
    };
    use windows::core::{HSTRING, Interface};
    use wry::WebViewExtWindows;

    focus_webview(webview);
    let Ok(wv28) = webview.webview().cast::<ICoreWebView2_28>() else {
        return;
    };
    let Ok(env15) = webview.environment().cast::<ICoreWebView2Environment15>() else {
        return;
    };
    unsafe {
        let Ok(find) = wv28.Find() else {
            return;
        };
        let Ok(opts) = env15.CreateFindOptions() else {
            return;
        };
        let _ = opts.SetFindTerm(&HSTRING::from(""));
        let _ = opts.SetShouldHighlightAllMatches(true);
        let _ = opts.SetSuppressDefaultFindDialog(false);
        let handler = FindStartCompletedHandler::create(Box::new(|_| Ok(())));
        let _ = find.Start(&opts, &handler);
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
pub fn is_cursor_in_window(_win: &tao::window::Window) -> bool {
    false
}
#[cfg(not(windows))]
pub fn attach_favicon_handler(
    _w: &wry::WebView,
    _id: u64,
    _p: tao::event_loop::EventLoopProxy<crate::UserEvent>,
) {}
#[cfg(not(windows))]
pub fn attach_navigation_sync(
    _w: &wry::WebView,
    _id: u64,
    _p: tao::event_loop::EventLoopProxy<crate::UserEvent>,
) {}
#[cfg(not(windows))]
pub fn configure_child_webview_window(_w: &wry::WebView, _bring_to_top: bool) {}
#[cfg(not(windows))]
pub fn notify_position_changed(_w: &wry::WebView) {}
#[cfg(not(windows))]
pub fn open_find_in_page(_w: &wry::WebView) {}
