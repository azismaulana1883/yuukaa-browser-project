//! Windows 10 & 11 platform helpers (DWM visual tier guard, WebView2 runtime check, native pickers).

use std::ffi::c_void;
use std::path::PathBuf;
use std::process::Command;

use yuukaa_core::compat::{self, VisualTier};

pub fn current_visual_tier() -> VisualTier {
    #[cfg(windows)]
    {
        let build = windows_version::OsVersion::current().build;
        compat::detect_visual_tier(Some(build))
    }
    #[cfg(not(windows))]
    {
        compat::detect_visual_tier(None)
    }
}

pub fn visual_tier_label() -> &'static str {
    match current_visual_tier() {
        VisualTier::Windows11Mica => "Windows 11 Mica/Glass",
        VisualTier::Windows10Frosted => "Windows 10 Frosted",
        VisualTier::Standard => "Standard Desktop",
    }
}

/// Applies dark/light titlebar attribute safely across Windows 10 21H2/22H2 and Windows 11.
/// Never calls Win11-only Mica APIs on Windows 10 builds < 22000.
#[cfg(windows)]
pub fn apply_window_chrome(hwnd: isize, dark: bool) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Dwm::{
        DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_STYLE, GetWindowLongPtrW, SetWindowLongPtrW, WS_CLIPCHILDREN,
    };

    let hwnd = HWND(hwnd as *mut c_void);
    let dark_val: i32 = i32::from(dark);
    unsafe {
        // Parent window hosts sibling WebView2 child HWNDs and needs WS_CLIPCHILDREN so
        // parent/shell redraws do not interfere with active DirectComposition child surfaces.
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        let clip = WS_CLIPCHILDREN.0 as isize;
        if (style & clip) == 0 {
            let _ = SetWindowLongPtrW(hwnd, GWL_STYLE, style | clip);
        }
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&raw const dark_val).cast(),
            std::mem::size_of::<i32>() as u32,
        );
        if current_visual_tier() == VisualTier::Windows11Mica {
            // DWMSBT_MAINWINDOW = 2 (Mica)
            let mica: i32 = 2;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_SYSTEMBACKDROP_TYPE,
                (&raw const mica).cast(),
                std::mem::size_of::<i32>() as u32,
            );
        }
    }
}

#[cfg(not(windows))]
pub fn apply_window_chrome(_hwnd: isize, _dark: bool) {}

/// Detects Windows 10/11 system dark mode (`HKCU\...\Personalize\AppsUseLightTheme`).
#[cfg(windows)]
pub fn detect_system_dark_mode() -> bool {
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_READ, RRF_RT_REG_DWORD, RegCloseKey, RegGetValueW,
        RegOpenKeyExW,
    };
    use windows::core::w;

    let subkey = w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    let mut hkey = HKEY::default();
    unsafe {
        if RegOpenKeyExW(HKEY_CURRENT_USER, subkey, Some(0), KEY_READ, &mut hkey).is_ok() {
            let mut val: u32 = 0;
            let mut size: u32 = std::mem::size_of::<u32>() as u32;
            let ok = RegGetValueW(
                hkey,
                None,
                w!("AppsUseLightTheme"),
                RRF_RT_REG_DWORD,
                None,
                Some((&raw mut val).cast()),
                Some(&mut size),
            )
            .is_ok();
            let _ = RegCloseKey(hkey);
            if ok {
                return val == 0;
            }
        }
    }
    true
}

#[cfg(not(windows))]
pub fn detect_system_dark_mode() -> bool {
    true
}

/// Verifies Evergreen WebView2 Runtime is installed (crucial on older Windows 10 machines).
#[cfg(windows)]
pub fn detect_webview2_version() -> Option<String> {
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, RRF_RT_REG_SZ, RegCloseKey,
        RegGetValueW, RegOpenKeyExW,
    };
    use windows::core::w;

    const SUBKEY_WOW: &str =
        r"SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
    const SUBKEY_NATIVE: &str =
        r"SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";

    for (root, subkey) in [
        (HKEY_LOCAL_MACHINE, SUBKEY_WOW),
        (HKEY_LOCAL_MACHINE, SUBKEY_NATIVE),
        (HKEY_CURRENT_USER, SUBKEY_NATIVE),
    ] {
        let wide: Vec<u16> = subkey.encode_utf16().chain(Some(0)).collect();
        let mut hkey = HKEY::default();
        unsafe {
            if RegOpenKeyExW(root, windows::core::PCWSTR(wide.as_ptr()), Some(0), KEY_READ, &mut hkey).is_ok() {
                let mut buf = [0u16; 128];
                let mut size = (buf.len() * 2) as u32;
                let ok = RegGetValueW(
                    hkey,
                    None,
                    w!("pv"),
                    RRF_RT_REG_SZ,
                    None,
                    Some(buf.as_mut_ptr().cast()),
                    Some(&mut size),
                )
                .is_ok();
                let _ = RegCloseKey(hkey);
                if ok {
                    let len = (size as usize / 2).saturating_sub(1);
                    let s = String::from_utf16_lossy(&buf[..len]);
                    if !s.trim().is_empty() && s.trim() != "0.0.0.0" {
                        return Some(s.trim().to_string());
                    }
                }
            }
        }
    }
    None
}

#[cfg(not(windows))]
pub fn detect_webview2_version() -> Option<String> {
    Some("131.0.0.0".to_string())
}

#[cfg(windows)]
pub fn show_error_dialog(title: &str, message: &str) {
    use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
    let t: Vec<u16> = title.encode_utf16().chain(Some(0)).collect();
    let m: Vec<u16> = message.encode_utf16().chain(Some(0)).collect();
    unsafe {
        MessageBoxW(
            None,
            windows::core::PCWSTR(m.as_ptr()),
            windows::core::PCWSTR(t.as_ptr()),
            MB_OK | MB_ICONERROR,
        );
    }
}

#[cfg(not(windows))]
pub fn show_error_dialog(title: &str, message: &str) {
    eprintln!("{title}: {message}");
}

/// Opens a native Windows file/folder dialog on a background thread (avoids WebView2 COM conflicts).
pub fn pick_folder(initial: &str) -> Option<PathBuf> {
    let script = format!(
        "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.FolderBrowserDialog; $d.SelectedPath = '{}'; if ($d.ShowDialog() -eq 'OK') {{ Write-Output $d.SelectedPath }}",
        initial.replace('\'', "''")
    );
    run_ps_picker(&script)
}

pub fn pick_image_file() -> Option<PathBuf> {
    let script = "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.OpenFileDialog; $d.Filter = 'Images|*.png;*.jpg;*.jpeg;*.webp'; if ($d.ShowDialog() -eq 'OK') { Write-Output $d.FileName }";
    run_ps_picker(script)
}

pub fn pick_save_sync_file() -> Option<PathBuf> {
    let script = "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.SaveFileDialog; $d.Filter = 'Yuukaa Sync Bundle|*.yuukaa'; $d.FileName = 'yuukaa-backup.yuukaa'; if ($d.ShowDialog() -eq 'OK') { Write-Output $d.FileName }";
    run_ps_picker(script)
}

pub fn pick_open_sync_file() -> Option<PathBuf> {
    let script = "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.OpenFileDialog; $d.Filter = 'Yuukaa Sync Bundle|*.yuukaa'; if ($d.ShowDialog() -eq 'OK') { Write-Output $d.FileName }";
    run_ps_picker(script)
}

fn run_ps_picker(script: &str) -> Option<PathBuf> {
    let out = Command::new("powershell")
        .args(["-NoProfile", "-STA", "-WindowStyle", "Hidden", "-Command", script])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if path.is_empty() {
        None
    } else {
        Some(PathBuf::from(path))
    }
}
