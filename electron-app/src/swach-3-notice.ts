import { dialog, shell } from 'electron';
import type Store from 'electron-store';

import type { StoreSchema } from './ipc-events.js';

/**
 * Swach 3 is the Tauri app. GitHub's latest release points at it as long as
 * this Electron release is published without being marked latest.
 */
const DOWNLOAD_URL = 'https://github.com/shipshapecode/swach/releases/latest';

/**
 * Tells Electron users at launch that Swach 3 is a separate app they need to
 * download. Swach 3 can't read this app's data, so it also tells them to
 * export first: on macOS, installing Swach 3 replaces this app.
 */
export async function showSwach3Notice(store: Store<StoreSchema>) {
  if (store.get('swach3NoticeDismissed')) return;

  const { response, checkboxChecked } = await dialog.showMessageBox({
    type: 'info',
    buttons: ['Download Swach 3', 'Later'],
    defaultId: 0,
    cancelId: 1,
    title: 'Swach 3 is here',
    message: 'Swach 3 is here',
    detail:
      'Swach 3 is a new app, and this version will no longer be updated.\n\n' +
      'Swach 3 does not bring your colors over by itself. Before you install ' +
      'it, export them from Settings > Data, then import the file in Swach 3. ' +
      'Signing in to Swach 3 only restores colors your account has already ' +
      'synced, so export even if you have an account.',
    checkboxLabel: "Don't remind me again",
  });

  if (checkboxChecked) store.set('swach3NoticeDismissed', true);
  if (response === 0) await shell.openExternal(DOWNLOAD_URL);
}
