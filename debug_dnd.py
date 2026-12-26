"""
Test 1: Does wryview's drag_drop_handler fire when we drag files?
Test 2: If we return False, does WebView2 handle it natively?

This will tell us whether the issue is at the wry level or at the 
Qt/Win32 level.
"""
import sys
from PyQt6.QtWidgets import QApplication, QMainWindow, QVBoxLayout, QWidget
from PyQt6.QtCore import QTimer
from qtwebview2 import QtWebViewWidget

def my_drag_handler(evt_type, paths, position):
    """
    Called by wry when a drag event occurs on the WebView.
    evt_type: 'enter', 'over', 'drop', 'leave'
    paths: list of file paths
    position: (x, y) tuple
    Returns: True = we handled it, False = let WebView2 handle natively
    """
    print(f"[DRAG-HANDLER] evt={evt_type} paths={paths} pos={position}", flush=True)
    # Return False = don't consume, let WebView2 handle it natively
    return False

class TestWindow(QMainWindow):
    def __init__(self):
        super().__init__()
        self.setWindowTitle("DnD Test - With drag_drop_handler")
        self.setGeometry(200, 200, 900, 700)
        self.setAcceptDrops(False)

        container = QWidget()
        layout = QVBoxLayout(container)
        layout.setContentsMargins(0, 0, 0, 0)

        # KEY: Pass drag_drop_handler to see if wry fires events
        self.webview = QtWebViewWidget(
            drag_drop_handler=my_drag_handler
        )
        layout.addWidget(self.webview)
        self.setCentralWidget(container)

    def showEvent(self, event):
        super().showEvent(event)
        QTimer.singleShot(1000, self._load)

    def _load(self):
        # Load an HTML page with a visible drop zone
        html = """
        <!DOCTYPE html>
        <html>
        <head><title>DnD Test</title></head>
        <body style="background:#1e1e1e; color:white; font-family:sans-serif; 
                     display:flex; align-items:center; justify-content:center; 
                     height:100vh; margin:0;">
        <div id="dropzone" style="width:500px; height:300px; border:3px dashed #666;
             border-radius:20px; display:flex; align-items:center; justify-content:center;
             font-size:24px; transition: all 0.3s;">
            📂 Drag a file here
        </div>
        <script>
        const dz = document.getElementById('dropzone');
        
        ['dragenter','dragover','dragleave','drop'].forEach(evt => {
            document.addEventListener(evt, function(e) {
                console.log('[JS] ' + evt + ' files=' + e.dataTransfer.files.length + 
                           ' types=' + Array.from(e.dataTransfer.types).join(','));
            }, true);
        });
        
        dz.addEventListener('dragenter', (e) => {
            e.preventDefault();
            dz.style.borderColor = '#4ade80';
            dz.style.background = 'rgba(74,222,128,0.1)';
            dz.textContent = '✅ Drop it!';
        });
        
        dz.addEventListener('dragover', (e) => {
            e.preventDefault();
        });
        
        dz.addEventListener('dragleave', (e) => {
            dz.style.borderColor = '#666';
            dz.style.background = 'transparent';
            dz.textContent = '📂 Drag a file here';
        });
        
        dz.addEventListener('drop', (e) => {
            e.preventDefault();
            const files = e.dataTransfer.files;
            if (files.length > 0) {
                dz.style.borderColor = '#3b82f6';
                dz.style.background = 'rgba(59,130,246,0.1)';
                dz.innerHTML = '🎉 Received: ' + files[0].name + '<br>Size: ' + files[0].size + ' bytes';
            } else {
                dz.textContent = '❌ No files in drop';
            }
        });
        </script>
        </body>
        </html>
        """
        self.webview.load_html(html)
        print("[INFO] Page loaded. Try dragging a file onto the drop zone.", flush=True)
        print("[INFO] Watch for [DRAG-HANDLER] messages in this console.", flush=True)

if __name__ == "__main__":
    app = QApplication(sys.argv)
    w = TestWindow()
    w.show()
    sys.exit(app.exec())
