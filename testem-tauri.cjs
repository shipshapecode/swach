'use strict';

const binary = process.platform === 'win32' ? 'Swach.exe' : 'Swach';

module.exports = {
  test_page: 'tests/index.html?hidepassed',
  cwd: 'dist',
  disable_watching: true,
  launchers: {
    Tauri: {
      exe: require('node:path').join(
        __dirname,
        'src-tauri/target/debug',
        binary
      ),
      args: ['<url>'],
      protocol: 'browser',
    },
  },
  launch_in_ci: ['Tauri'],
  launch_in_dev: ['Tauri'],
  browser_start_timeout: 120,
  // WebKitGTK and WKWebView throttle timers in windows they consider hidden,
  // which can stall a long acceptance test past the default 10s.
  browser_disconnect_timeout: 120,
};
