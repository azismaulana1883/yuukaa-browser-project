import ctypes, ctypes.wintypes, time
from PyQt6.QtWidgets import QApplication, QMainWindow
from PyQt6.QtCore import QUrl
from qtwebview2 import QtWebViewWidget
import sys

# A simple script to open a WebView2 window and enumerate its children
app = QApplication(sys.argv)
win = QMainWindow()
win.resize(800, 600)
webview = QtWebViewWidget()
webview.load(QUrl("https://www.google.com"))
win.setCentralWidget(webview)
win.show()

def check_children():
    user32  = ctypes.windll.user32
    ole32   = ctypes.windll.ole32
    main_hwnd = int(win.winId())
    print(f"Main HWND: {main_hwnd}")
    
    @ctypes.WINFUNCTYPE(ctypes.c_bool, ctypes.wintypes.HWND, ctypes.wintypes.LPARAM)
    def enum_cb(hwnd, _):
        buf = ctypes.create_unicode_buffer(256)
        user32.GetClassNameW(hwnd, buf, 256)
        cls = buf.value
        print(f"  Child HWND: {hwnd} Class: {cls}")
        if any(x in cls for x in ['Chrome', 'WebView2', 'EdgeWebView', 'D3DWindow']):
            hr = ole32.RevokeDragDrop(ctypes.wintypes.HWND(hwnd))
            print(f"    Revoked! Result: {hr:#010x}")
        return True

    user32.EnumChildWindows(
        ctypes.wintypes.HWND(main_hwnd), enum_cb, ctypes.wintypes.LPARAM(0)
    )

from PyQt6.QtCore import QTimer
QTimer.singleShot(3000, check_children)
QTimer.singleShot(4000, app.quit)

app.exec()
