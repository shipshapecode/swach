'use strict';

// The Tauri app's webviews: WebView2 on Windows, WKWebView from macOS 12 (the
// bundle's minimum) and WebKitGTK on Linux.
module.exports = {
  browsers: ['last 2 Chrome versions', 'last 2 Edge versions', 'Safari >= 15'],
};
