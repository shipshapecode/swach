import { renameSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

import { autoUpdater, ipcMain } from 'electron';
import { type Menubar } from 'menubar';

/** Calls waiting for the renderer's next export. */
let waiting: (() => void)[] = [];

/**
 * Saves what the renderer exports for the Tauri app to
 * `<userData>/swach-migration.json`, the `<config dir>/Swach` folder the
 * Tauri app reads it from on every platform.
 */
export function setupMigrationExport(mb: Menubar) {
  ipcMain.on('writeMigration', (_channel, json: string) => {
    const path = join(mb.app.getPath('userData'), 'swach-migration.json');

    // Written whole and then moved into place, so the Tauri app never reads
    // half an export.
    try {
      writeFileSync(`${path}.tmp`, json);
      renameSync(`${path}.tmp`, path);
    } catch (error) {
      console.error('[Migration] Could not save the export:', error);
    }

    const resolved = waiting;
    waiting = [];
    resolved.forEach((resolve) => resolve());
  });

  // The macOS update installs, and the snap refreshes, once Swach quits, so
  // the export taken then is the one the Tauri app starts from.
  let exported = false;
  // `quitAndInstall` exports before it starts, and closes the window first.
  autoUpdater.on('before-quit-for-update', () => {
    exported = true;
  });
  mb.app.on('before-quit', (event) => {
    if (exported) return;

    event.preventDefault();
    void requestMigrationExport(mb).finally(() => {
      exported = true;
      mb.app.quit();
    });
  });
}

/**
 * Asks the renderer for a fresh export and waits until it is saved, or
 * gives up after `timeout` milliseconds so quitting never hangs on it.
 */
export function requestMigrationExport(
  mb: Menubar,
  timeout = 5000
): Promise<void> {
  const window = mb.window;
  if (!window || window.isDestroyed()) return Promise.resolve();

  return new Promise((resolve) => {
    const timer = setTimeout(resolve, timeout);
    waiting.push(() => {
      clearTimeout(timer);
      resolve();
    });
    window.webContents.send('exportMigration');
  });
}
