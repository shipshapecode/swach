import { autoUpdater, dialog } from 'electron';
import { type Menubar } from 'menubar';

import { requestMigrationExport } from './migration.js';

/**
 * Each release's `squirrel-darwin.json` names its own macOS zip. Once the
 * latest release is the Tauri app, this installs it in place of this one,
 * which Squirrel accepts because both are signed by the same team with the
 * same bundle identifier.
 */
const MACOS_FEED =
  'https://github.com/shipshapecode/swach/releases/latest/download/squirrel-darwin.json';

export const setupUpdateServer = (mb: Menubar) => {
  if (process.platform === 'darwin') {
    autoUpdater.setFeedURL({ url: MACOS_FEED, serverType: 'json' });
  } else {
    autoUpdater.setFeedURL({
      url: `https://download.swach.io/update/${process.platform}/${mb.app.getVersion()}`,
    });
  }

  // Checks for updates every 30 minutes
  const checkForUpdatesInterval = setInterval(
    () => {
      autoUpdater.checkForUpdates();
    },
    30 * 60 * 1000
  );

  autoUpdater.on('update-downloaded', (event, releaseNotes, releaseName) => {
    clearInterval(checkForUpdatesInterval);
    autoUpdater.removeAllListeners('update-not-available');
    const dialogOpts = {
      type: 'question' as const,
      buttons: ['Restart', 'Later'],
      title: 'Application Update',
      message: process.platform === 'win32' ? releaseNotes : releaseName,
      detail:
        'A new version has been downloaded. Restart the application to apply the updates.',
    };

    void dialog.showMessageBox(dialogOpts).then(async (returnValue) => {
      if (returnValue.response === 0) {
        // `quitAndInstall` closes the window before `before-quit`, so the
        // export for the next version is taken first.
        await requestMigrationExport(mb);
        autoUpdater.quitAndInstall();
      }
    });
  });

  autoUpdater.on('error', (message) => {
    autoUpdater.removeAllListeners('update-not-available');
    console.error('There was a problem updating the application');
    console.error(message);
  });

  return autoUpdater;
};
