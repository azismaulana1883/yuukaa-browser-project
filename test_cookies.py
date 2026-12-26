import sys
from PyQt6.QtWidgets import QApplication
import qtwebview2.widget

app = QApplication(sys.argv)
w = qtwebview2.widget.QtWebViewWidget()
print(w.cookies_for_url('https://google.com'))
app.quit()
