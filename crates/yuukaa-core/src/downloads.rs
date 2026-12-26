use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use url::Url;
use uuid::Uuid;

pub const DOWNLOAD_EXTENSIONS: &[&str] = &[
    ".zip", ".rar", ".7z", ".tar", ".gz", ".xz", ".bz2", ".exe", ".msi", ".apk", ".dmg", ".pkg",
    ".deb", ".rpm", ".pdf", ".doc", ".docx", ".xls", ".xlsx", ".ppt", ".pptx", ".mp4", ".mkv",
    ".avi", ".mov", ".wmv", ".flv", ".mp3", ".wav", ".flac", ".aac", ".ogg", ".iso", ".img", ".bin",
    ".torrent",
];

const WINDOWS_RESERVED_NAMES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DownloadStatus {
    Queued,
    Downloading,
    Paused,
    Completed,
    Cancelled,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DownloadItem {
    pub id: String,
    pub url: String,
    pub filename: String,
    pub save_path: String,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub speed_bps: u64,
    pub status: DownloadStatus,
    pub error: Option<String>,
}

impl DownloadItem {
    pub fn percent(&self) -> u8 {
        self.downloaded_bytes
            .saturating_mul(100)
            .checked_div(self.total_bytes)
            .map(|p| p.min(100) as u8)
            .unwrap_or(0)
    }
}

pub fn is_download_url(raw_url: &str) -> bool {
    let lower = raw_url.to_ascii_lowercase();
    let path_only = lower.split(['?', '#']).next().unwrap_or(&lower);
    if DOWNLOAD_EXTENSIONS.iter().any(|ext| path_only.ends_with(ext)) {
        return true;
    }
    (lower.contains("drive.google.com") || lower.contains("drive.usercontent.google.com"))
        && lower.contains("confirm=")
}

/// Guards against downloading a Google Drive HTML login/error page as a binary file.
pub fn is_invalid_gdrive_html_response(url: &str, content_type: &str) -> bool {
    let u = url.to_ascii_lowercase();
    let ct = content_type.to_ascii_lowercase();
    u.contains("drive.usercontent.google.com") && ct.contains("text/html")
}

/// Extracts filename from `Content-Disposition` (supports RFC 5987 `filename*=` and legacy `filename=`).
pub fn parse_content_disposition_filename(header: &str) -> Option<String> {
    for part in header.split(';') {
        let p = part.trim();
        if let Some(rest) = p
            .strip_prefix("filename*=")
            .or_else(|| p.strip_prefix("FILENAME*="))
        {
            let value = rest.split("''").nth(1).unwrap_or(rest).trim_matches('"');
            if let Ok(decoded) = percent_encoding::percent_decode_str(value).decode_utf8() {
                let s = sanitize_filename(&decoded);
                if !s.is_empty() {
                    return Some(s);
                }
            }
        }
    }
    for part in header.split(';') {
        let p = part.trim();
        if let Some(rest) = p
            .strip_prefix("filename=")
            .or_else(|| p.strip_prefix("FILENAME="))
        {
            let s = sanitize_filename(rest.trim_matches(['"', '\'', ' ']));
            if !s.is_empty() {
                return Some(s);
            }
        }
    }
    None
}

/// Sanitizes untrusted filenames for Windows 10/11 & Android filesystems.
/// Blocks path traversal, illegal chars `<>:"/\|?*`, control chars, trailing dots/spaces,
/// and Windows reserved device names (`CON`, `NUL`, `COM1`, etc.).
pub fn sanitize_filename(raw: &str) -> String {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or(raw);
    let mut cleaned: String = base
        .chars()
        .map(|c| {
            if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect();
    cleaned = cleaned.trim_matches([' ', '.']).to_string();
    if cleaned.is_empty() || cleaned == ".." {
        return "downloaded_file".to_string();
    }

    let stem = cleaned.split('.').next().unwrap_or(&cleaned).to_ascii_uppercase();
    if WINDOWS_RESERVED_NAMES.contains(&stem.as_str()) {
        cleaned.insert(0, '_');
    }

    // Keep reasonable filename length
    if cleaned.chars().count() > 180 {
        cleaned = cleaned.chars().take(180).collect();
    }
    cleaned
}

pub fn filename_from_url(raw_url: &str) -> String {
    if let Ok(parsed) = Url::parse(raw_url)
        && let Some(seg) = parsed.path_segments().and_then(|mut s| s.next_back())
        && !seg.is_empty()
    {
        let decoded = percent_encoding::percent_decode_str(seg)
            .decode_utf8_lossy()
            .to_string();
        return sanitize_filename(&decoded);
    }
    "downloaded_file".to_string()
}

pub fn allocate_unique_path(dir: &Path, filename: &str) -> PathBuf {
    let safe = sanitize_filename(filename);
    let candidate = dir.join(&safe);
    if !candidate.exists() {
        return candidate;
    }
    let p = Path::new(&safe);
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("file");
    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("");
    for i in 1..10_000 {
        let next = if ext.is_empty() {
            format!("{stem} ({i})")
        } else {
            format!("{stem} ({i}).{ext}")
        };
        let path = dir.join(next);
        if !path.exists() {
            return path;
        }
    }
    dir.join(format!("{}-{}", Uuid::new_v4(), safe))
}

#[derive(Clone)]
pub struct DownloadHandle {
    pub id: String,
    paused: Arc<AtomicBool>,
    cancelled: Arc<AtomicBool>,
}

impl DownloadHandle {
    pub fn pause(&self) {
        self.paused.store(true, Ordering::SeqCst);
    }
    pub fn resume(&self) {
        self.paused.store(false, Ordering::SeqCst);
    }
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }
    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::SeqCst)
    }
}

/// Starts a background download using `ureq` + `rustls` with Range resume, pause/cancel,
/// privacy headers, cookie forwarding, and Google Drive HTML-error guard.
pub fn spawn_download(
    url: String,
    save_dir: PathBuf,
    cookie_header: Option<String>,
    send_gpc_dnt: bool,
    state: Arc<Mutex<Vec<DownloadItem>>>,
) -> DownloadHandle {
    let id = Uuid::new_v4().to_string();
    let paused = Arc::new(AtomicBool::new(false));
    let cancelled = Arc::new(AtomicBool::new(false));
    let handle = DownloadHandle {
        id: id.clone(),
        paused: Arc::clone(&paused),
        cancelled: Arc::clone(&cancelled),
    };

    let initial_name = filename_from_url(&url);
    {
        if let Ok(mut list) = state.lock() {
            list.insert(
                0,
                DownloadItem {
                    id: id.clone(),
                    url: url.clone(),
                    filename: initial_name,
                    save_path: save_dir.to_string_lossy().to_string(),
                    downloaded_bytes: 0,
                    total_bytes: 0,
                    speed_bps: 0,
                    status: DownloadStatus::Queued,
                    error: None,
                },
            );
        }
    }

    thread::spawn(move || {
        let update = |f: &dyn Fn(&mut DownloadItem)| {
            if let Ok(mut list) = state.lock()
                && let Some(item) = list.iter_mut().find(|i| i.id == id)
            {
                f(item);
            }
        };

        if let Err(e) = fs::create_dir_all(&save_dir) {
            update(&|item| {
                item.status = DownloadStatus::Failed;
                item.error = Some(format!("Gagal membuat folder unduhan: {e}"));
            });
            return;
        }

        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(60)))
            .build()
            .into();

        // Probe headers first for Content-Disposition and Content-Length
        let mut req = agent
            .get(&url)
            .header("User-Agent", crate::USER_AGENT_PRODUCT);
        if let Some(ref c) = cookie_header
            && !c.is_empty()
        {
            req = req.header("Cookie", c);
        }
        for (k, v) in crate::privacy::privacy_headers(send_gpc_dnt) {
            req = req.header(k, v);
        }

        let resp = match req.call() {
            Ok(r) => r,
            Err(e) => {
                update(&|item| {
                    item.status = DownloadStatus::Failed;
                    item.error = Some(format!("Koneksi gagal: {e}"));
                });
                return;
            }
        };

        let content_type = resp
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string();
        if is_invalid_gdrive_html_response(&url, &content_type) {
            update(&|item| {
                item.status = DownloadStatus::Failed;
                item.error = Some("Download gagal: sesi Google Drive tidak valid (HTML diterima).".to_string());
            });
            return;
        }

        let filename = resp
            .headers()
            .get("content-disposition")
            .and_then(|v| v.to_str().ok())
            .and_then(parse_content_disposition_filename)
            .unwrap_or_else(|| filename_from_url(&url));

        let total_bytes = resp
            .headers()
            .get("content-length")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(0);

        let final_path = allocate_unique_path(&save_dir, &filename);
        let save_str = final_path.to_string_lossy().to_string();
        update(&|item| {
            item.filename = final_path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or(&filename)
                .to_string();
            item.save_path = save_str.clone();
            item.total_bytes = total_bytes;
            item.status = DownloadStatus::Downloading;
        });

        let mut downloaded = 0u64;
        let started = Instant::now();
        let mut first_resp = Some(resp);

        loop {
            if cancelled.load(Ordering::SeqCst) {
                let _ = fs::remove_file(&final_path);
                update(&|item| {
                    item.status = DownloadStatus::Cancelled;
                    item.speed_bps = 0;
                });
                return;
            }

            if paused.load(Ordering::SeqCst) {
                update(&|item| {
                    item.status = DownloadStatus::Paused;
                    item.speed_bps = 0;
                });
                thread::sleep(Duration::from_millis(250));
                continue;
            }

            let mut current_resp = if let Some(r) = first_resp.take() {
                r
            } else {
                let mut r = agent
                    .get(&url)
                    .header("User-Agent", crate::USER_AGENT_PRODUCT)
                    .header("Range", format!("bytes={downloaded}-"));
                if let Some(ref c) = cookie_header
                    && !c.is_empty()
                {
                    r = r.header("Cookie", c);
                }
                match r.call() {
                    Ok(ok) => ok,
                    Err(e) => {
                        update(&|item| {
                            item.status = DownloadStatus::Failed;
                            item.error = Some(format!("Gagal melanjutkan unduhan: {e}"));
                        });
                        return;
                    }
                }
            };

            let file_res = OpenOptions::new()
                .create(true)
                .append(downloaded > 0)
                .write(true)
                .truncate(downloaded == 0)
                .open(&final_path);
            let mut file = match file_res {
                Ok(f) => f,
                Err(e) => {
                    update(&|item| {
                        item.status = DownloadStatus::Failed;
                        item.error = Some(format!("Gagal menulis file: {e}"));
                    });
                    return;
                }
            };

            let mut reader = current_resp.body_mut().as_reader();
            let mut buf = [0u8; 16 * 1024];
            let mut eof = false;

            loop {
                if cancelled.load(Ordering::SeqCst) || paused.load(Ordering::SeqCst) {
                    break;
                }
                match reader.read(&mut buf) {
                    Ok(0) => {
                        eof = true;
                        break;
                    }
                    Ok(n) => {
                        if let Err(e) = file.write_all(&buf[..n]) {
                            update(&|item| {
                                item.status = DownloadStatus::Failed;
                                item.error = Some(format!("Error penulisan disk: {e}"));
                            });
                            return;
                        }
                        downloaded += n as u64;
                        let secs = started.elapsed().as_secs_f64().max(0.001);
                        let speed = (downloaded as f64 / secs) as u64;
                        update(&|item| {
                            item.downloaded_bytes = downloaded;
                            item.speed_bps = speed;
                            item.status = DownloadStatus::Downloading;
                        });
                    }
                    Err(e) => {
                        update(&|item| {
                            item.status = DownloadStatus::Failed;
                            item.error = Some(format!("Error membaca stream: {e}"));
                        });
                        return;
                    }
                }
            }

            if eof || (total_bytes > 0 && downloaded >= total_bytes) {
                update(&|item| {
                    item.downloaded_bytes = downloaded;
                    if item.total_bytes == 0 {
                        item.total_bytes = downloaded;
                    }
                    item.speed_bps = 0;
                    item.status = DownloadStatus::Completed;
                });
                return;
            }
        }
    });

    handle
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_windows_reserved_and_traversal_filenames() {
        assert_eq!(sanitize_filename("../../evil<file>:*.exe"), "evil_file___.exe");
        assert_eq!(sanitize_filename("CON.txt"), "_CON.txt");
        assert_eq!(sanitize_filename("NUL"), "_NUL");
        assert_eq!(sanitize_filename("laporan akhir 日本語.pdf"), "laporan akhir 日本語.pdf");
        assert_eq!(sanitize_filename("...  "), "downloaded_file");
    }

    #[test]
    fn parses_content_disposition_legacy_and_rfc5987() {
        assert_eq!(
            parse_content_disposition_filename("attachment; filename=\"setup-1.0.msi\""),
            Some("setup-1.0.msi".to_string())
        );
        assert_eq!(
            parse_content_disposition_filename("attachment; filename*=UTF-8''hello%20world.zip"),
            Some("hello world.zip".to_string())
        );
    }

    #[test]
    fn catches_gdrive_html_error_page_and_classifies_downloads() {
        assert!(is_invalid_gdrive_html_response(
            "https://drive.usercontent.google.com/download?id=123",
            "text/html; charset=utf-8"
        ));
        assert!(!is_invalid_gdrive_html_response(
            "https://drive.usercontent.google.com/download?id=123",
            "application/octet-stream"
        ));
        assert!(is_download_url("https://example.com/archive.zip?token=abc"));
        assert!(!is_download_url("https://example.com/page.html"));
    }
}
