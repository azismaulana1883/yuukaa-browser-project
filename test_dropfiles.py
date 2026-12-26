import sys
import ctypes
import ctypes.wintypes
from PyQt6.QtWidgets import QApplication, QMainWindow, QTabBar, QVBoxLayout, QWidget
from PyQt6.QtCore import QUrl
from qtwebview2 import QtWebViewWidget

# A simple script to test DragAcceptFiles
app = QApplication(sys.argv)
win = QMainWindow()
win.resize(800, 600)

central = QWidget()
win.setCentralWidget(central)
layout = QVBoxLayout(central)

class NativeTabBar(QTabBar):
    def __init__(self):
        super().__init__()
        self.addTab("Tab 1")
        self.addTab("Tab 2")
        from PyQt6.QtCore import Qt
        self.setAttribute(Qt.WidgetAttribute.WA_NativeWindow, True)
        
        # Register for WM_DROPFILES
        ctypes.windll.shell32.DragAcceptFiles(int(self.winId()), True)

    def nativeEvent(self, eventType, message):
        import sip
        WM_DROPFILES = 0x0233
        msg = ctypes.wintypes.MSG.from_address(int(message))
        if msg.message == WM_DROPFILES:
            hDrop = msg.wParam
            count = ctypes.windll.shell32.DragQueryFileW(hDrop, 0xFFFFFFFF, None, 0)
            files = []
            for i in range(count):
                buf = ctypes.create_unicode_buffer(260)
                ctypes.windll.shell32.DragQueryFileW(hDrop, i, buf, ctypes.sizeof(buf))
                files.append(buf.value)
            ctypes.windll.shell32.DragFinish(hDrop)
            print(f"Dropped files on TabBar: {files}")
            return True, 0
        return super().nativeEvent(eventType, message)

tab_bar = NativeTabBar()
layout.addWidget(tab_bar)

webview = QtWebViewWidget()
webview.setUrl(QUrl("https://remove.bg"))
layout.addWidget(webview)

win.show()
sys.exit(app.exec())
