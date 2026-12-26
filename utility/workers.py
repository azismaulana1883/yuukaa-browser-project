import os
import urllib.request
import urllib.error
import urllib.parse
from urllib.parse import urlparse
import threading
from PyQt6.QtCore import QThread, pyqtSignal
import json

# ======================================
# DOWNLOAD MANAGER
# ======================================
DOWNLOAD_EXTENSIONS = (
    '.zip', '.rar', '.7z', '.tar', '.gz', '.xz', '.bz2',
    '.exe', '.msi', '.apk', '.dmg', '.pkg', '.deb', '.rpm',
    '.pdf', '.doc', '.docx', '.xls', '.xlsx', '.ppt', '.pptx',
    '.mp4', '.mkv', '.avi', '.mov', '.wmv', '.flv',
    '.mp3', '.wav', '.flac', '.aac', '.ogg',
    '.iso', '.img', '.bin', '.torrent'
)

class DownloadWorker(QThread):
    progress = pyqtSignal(object)  # dict containing progress info
    finished = pyqtSignal(str)
    error = pyqtSignal(str)

    def __init__(self, url, cookies, save_path):
        super().__init__()
        self.url = url
        self.cookies = cookies
        self.save_path = save_path
        self._is_paused = False
        self._is_cancelled = False
        self._lock = threading.Lock()

    def pause(self):
        with self._lock:
            self._is_paused = True

    def resume(self):
        with self._lock:
            self._is_paused = False

    def cancel(self):
        with self._lock:
            self._is_cancelled = True

    def run(self):
        try:
            req = urllib.request.Request(self.url, headers={"User-Agent": "YuukaaBrowser/14.0"})
            cookie_str = ""
            if self.cookies:
                parts = []
                for c in self.cookies:
                    name = ""
                    value = ""
                    if isinstance(c, dict):
                        name = c.get("name", "")
                        value = c.get("value", "")
                    else:
                        if hasattr(c, "name"):
                            name = c.name() if callable(c.name) else c.name
                        if hasattr(c, "value"):
                            value = c.value() if callable(c.value) else c.value
                            
                        if hasattr(name, "data"):
                            name = name.data().decode("utf-8")
                        elif isinstance(name, bytes):
                            name = name.decode("utf-8")
                            
                        if hasattr(value, "data"):
                            value = value.data().decode("utf-8")
                        elif isinstance(value, bytes):
                            value = value.decode("utf-8")
                    if name and value:
                        parts.append(f"{name}={value}")
                
                cookie_str = "; ".join(parts)
                if cookie_str:
                    req.add_header("Cookie", cookie_str)
            
            # Initial request to get headers
            total_size = 0
            filename = "downloaded_file"
            with urllib.request.urlopen(req, timeout=15) as res:
                content_type = res.headers.get("Content-Type", "")
                
                # Prevent downloading HTML error pages for Google Drive
                if "text/html" in content_type.lower() and "drive.usercontent.google.com" in self.url:
                    self.error.emit("Download Gagal: Sesi Google Drive tidak valid.")
                    return

                cd = res.headers.get("Content-Disposition", "")
                if "filename=" in cd:
                    parts = cd.split("filename=")
                    if len(parts) > 1:
                        filename = parts[1].split(";")[0].strip('"\'')
                else:
                    parsed = urlparse(self.url)
                    bname = os.path.basename(parsed.path)
                    if bname:
                        filename = bname
                
                ts = res.headers.get("Content-Length")
                total_size = int(ts) if ts else 0

            final_path = os.path.join(self.save_path, filename)
            base, ext = os.path.splitext(final_path)
            counter = 1
            while os.path.exists(final_path):
                final_path = f"{base} ({counter}){ext}"
                counter += 1

            downloaded = 0
            mode = 'wb'
            import time
            start_time = time.time()
            is_chunked_done = False

            while not is_chunked_done:
                with self._lock:
                    if self._is_cancelled:
                        break
                    is_paused = self._is_paused

                if is_paused:
                    self._emit_progress(filename, downloaded, total_size, 0, "Paused")
                    time.sleep(0.5)
                    continue

                req = urllib.request.Request(self.url, headers={"User-Agent": "YuukaaBrowser/14.0"})
                if cookie_str:
                    req.add_header("Cookie", cookie_str)
                if downloaded > 0:
                    req.add_header("Range", f"bytes={downloaded}-")

                try:
                    with urllib.request.urlopen(req, timeout=15) as res:
                        with open(final_path, mode) as f:
                            while True:
                                with self._lock:
                                    if self._is_cancelled or self._is_paused:
                                        break
                                
                                chunk = res.read(8192)
                                if not chunk:
                                    is_chunked_done = True
                                    break
                                
                                f.write(chunk)
                                downloaded += len(chunk)
                                
                                elapsed = time.time() - start_time
                                speed = downloaded / elapsed if elapsed > 0 else 0
                                self._emit_progress(filename, downloaded, total_size, speed, "Downloading")
                except Exception as e:
                    if not self._is_cancelled:
                        time.sleep(2) # retry delay

                if total_size > 0 and downloaded >= total_size:
                    is_chunked_done = True
                
                mode = 'ab'

            if self._is_cancelled:
                if os.path.exists(final_path):
                    try:
                        os.remove(final_path)
                    except:
                        pass
                self._emit_progress(filename, 0, total_size, 0, "Cancelled")
                self.error.emit("Download cancelled")
            else:
                self._emit_progress(filename, downloaded, total_size, 0, "Finished")
                self.finished.emit(final_path)

        except Exception as e:
            self.error.emit(str(e))

    def _emit_progress(self, filename, downloaded, total, speed, status):
        pct = int((downloaded / total) * 100) if total > 0 else 0
        self.progress.emit({
            "filename": filename,
            "pct": pct,
            "downloaded": downloaded,
            "total": total,
            "speed": speed,
            "status": status
        })


# ======================================
# AUTO-SUGGEST WORKER
# ======================================
class SuggestWorker(QThread):
    suggestions_ready = pyqtSignal(list, list)
    
    def __init__(self, browser_window):
        super().__init__(browser_window)
        self.browser = browser_window
        self.query = ""
        self._lock = threading.Lock()
        
    def set_query(self, query):
        with self._lock:
            self.query = query
        
    def run(self):
        with self._lock:
            q = self.query.lower()
        if not q or not q.strip():
            self.suggestions_ready.emit([], [])
            return
            
        local_matches = []
        if hasattr(self.browser, 'bookmarks'):
            for b in self.browser.bookmarks:
                if q in b.get('title', '').lower() or q in b.get('url', '').lower():
                    local_matches.append(b)
                    if len(local_matches) >= 3:
                        break
                        
        url = f"https://duckduckgo.com/ac/?q={urllib.parse.quote(q)}&type=list"
        req = urllib.request.Request(url, headers={'User-Agent': 'Mozilla/5.0 (Windows NT 10.0; Win64; x64)'})
        try:
            with urllib.request.urlopen(req, timeout=2) as response:
                data = json.loads(response.read().decode('utf-8'))
                if len(data) > 1 and isinstance(data[1], list):
                    self.suggestions_ready.emit(local_matches, data[1][:7])
        except:
            self.suggestions_ready.emit(local_matches, [])
