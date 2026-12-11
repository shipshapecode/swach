import Service from '@ember/service';

import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

export type NativeOs = 'darwin' | 'linux' | 'win32';
export type OsTheme = 'light' | 'dark';
export type PickerTarget = 'global' | 'contrastBg' | 'contrastFg';

interface NativeEvents {
  changeColor: [color: string];
  exportMigration: [];
  openContrastChecker: [];
  openSharedPalette: [query: string];
  pickContrastBgColor: [color: string];
  pickContrastFgColor: [color: string];
  setTheme: [theme: OsTheme];
  undoRedo: [type: 'undo' | 'redo'];
}

interface NativeCommands {
  app_version: { args: void; returns: string };
  check_for_updates: { args: void; returns: void };
  copy_to_clipboard: { args: { text: string }; returns: void };
  export_data: { args: { json: string }; returns: void };
  finish_migration: { args: void; returns: void };
  import_data: { args: void; returns: string | null };
  launch_picker: { args: { target: PickerTarget }; returns: void };
  notify: { args: { title: string; body: string }; returns: void };
  open_external: { args: { url: string }; returns: void };
  os_theme: { args: void; returns: OsTheme };
  pending_migration: { args: void; returns: string | null };
  quit: { args: void; returns: void };
  set_auto_start: { args: { enabled: boolean }; returns: void };
  set_show_dock_icon: { args: { show: boolean }; returns: void };
  show_dock_icon: { args: void; returns: boolean };
  take_shared_palettes: { args: void; returns: string[] | null };
  write_migration: { args: { json: string }; returns: void };
}

type Command = keyof NativeCommands;

interface NativeBridge {
  os: NativeOs;
  /** Whether a native Edit menu owns the undo and redo shortcuts. */
  editMenu: boolean;
  /** Whether the webview shows the web Notification API's notifications. */
  webNotifications: boolean;
  /** Whether this is the Electron app, which leaves its data for Tauri. */
  exportsMigration: boolean;
  call<C extends Command>(
    command: C,
    args: NativeCommands[C]['args']
  ): Promise<NativeCommands[C]['returns']>;
  listen(event: string, handler: (payload: unknown) => void): () => void;
}

const tauriBridge = (os: NativeOs): NativeBridge => ({
  os,
  editMenu: os === 'darwin',
  webNotifications: false,
  exportsMigration: false,
  call: (command, args) => invoke(command, args ?? {}),
  listen(event, handler) {
    let stopped = false;
    let unlisten: (() => void) | undefined;

    void listen(event, ({ payload }) => handler(payload)).then((stop) => {
      if (stopped) stop();
      else unlisten = stop;
    });

    return () => {
      stopped = true;
      unlisten?.();
    };
  },
});

/** `null` marks a command the Electron app has no equivalent for. */
type ElectronMessage = [channel: string, ...args: unknown[]] | null;

const electronMessages: {
  [C in Command]: (args: NativeCommands[C]['args']) => ElectronMessage;
} = {
  app_version: () => ['getAppVersion'],
  check_for_updates: () => ['checkForUpdates'],
  copy_to_clipboard: ({ text }) => ['copyColorToClipboard', text],
  export_data: ({ json }) => ['exportData', json],
  finish_migration: () => null,
  import_data: () => ['importData'],
  launch_picker: ({ target }) => [
    {
      global: 'launchPicker',
      contrastBg: 'launchContrastBgPicker',
      contrastFg: 'launchContrastFgPicker',
    }[target],
  ],
  notify: () => null,
  open_external: ({ url }) => ['open-external', url],
  os_theme: () => ['getShouldUseDarkColors'],
  pending_migration: () => null,
  quit: () => ['exitApp'],
  set_auto_start: ({ enabled }) => ['enableDisableAutoStart', enabled],
  set_show_dock_icon: ({ show }) => ['setShowDockIcon', show],
  show_dock_icon: () => ['getStoreValue', 'showDockIcon'],
  take_shared_palettes: () => null,
  write_migration: ({ json }) => ['writeMigration', json],
};

const electronReplies = new Set<Command>([
  'app_version',
  'import_data',
  'open_external',
  'os_theme',
  'show_dock_icon',
]);

const electronBridge = (
  api: NonNullable<Window['electronAPI']>
): NativeBridge => ({
  os: api.platform,
  editMenu: true,
  webNotifications: true,
  exportsMigration: true,
  call<C extends Command>(command: C, args: NativeCommands[C]['args']) {
    const message = electronMessages[command](args);

    if (!message) {
      return Promise.resolve(null) as Promise<NativeCommands[C]['returns']>;
    }

    const [channel, ...rest] = message;

    if (electronReplies.has(command)) {
      return api.ipcRenderer.invoke(channel, ...rest) as Promise<
        NativeCommands[C]['returns']
      >;
    }

    api.ipcRenderer.send(channel, ...rest);
    return Promise.resolve() as Promise<NativeCommands[C]['returns']>;
  },
  listen(event, handler) {
    const subscription = api.ipcRenderer.on(event, handler);
    return () => api.ipcRenderer.off(event, subscription);
  },
});

function detectBridge(): NativeBridge | undefined {
  if (typeof window === 'undefined') return undefined;
  if (window.__SWACH_NATIVE__) return tauriBridge(window.__SWACH_NATIVE__.os);
  if (window.electronAPI) return electronBridge(window.electronAPI);
  return undefined;
}

const bridge = detectBridge();

export const isNativeApp = bridge !== undefined;
export const nativeOs = bridge?.os;

export default class PlatformService extends Service {
  readonly isNative = isNativeApp;
  readonly os = nativeOs;
  readonly hasEditMenu = bridge?.editMenu ?? false;
  readonly exportsMigration = bridge?.exportsMigration ?? false;

  on<E extends keyof NativeEvents>(
    event: E,
    handler: (...args: NativeEvents[E]) => void
  ): () => void {
    if (!bridge) return () => {};

    return bridge.listen(event, (payload) => {
      const args = (payload === undefined || payload === null
        ? []
        : [payload]) as unknown as NativeEvents[E];
      handler(...args);
    });
  }

  checkForUpdates(): void {
    this.#fire('check_for_updates', undefined);
  }

  copyToClipboard(text: string): void {
    this.#fire('copy_to_clipboard', { text });
  }

  exportData(json: string): void {
    this.#fire('export_data', { json });
  }

  /** Leaves everything for the Tauri app, in the Electron app only. */
  writeMigration(json: string): void {
    this.#fire('write_migration', { json });
  }

  getAppVersion(): Promise<string> {
    return this.#call('app_version', undefined);
  }

  getOsTheme(): Promise<OsTheme> {
    return this.#call('os_theme', undefined);
  }

  getShowDockIcon(): Promise<boolean> {
    return this.#call('show_dock_icon', undefined);
  }

  importData(): Promise<string | null> {
    return this.#call('import_data', undefined);
  }

  notify(title: string, body: string): void {
    if (bridge?.webNotifications) {
      new window.Notification(title, { body, silent: true });
    } else {
      this.#fire('notify', { title, body });
    }
  }

  launchPicker(target: PickerTarget = 'global'): void {
    this.#fire('launch_picker', { target });
  }

  openExternal(url: string): void {
    this.#fire('open_external', { url });
  }

  quit(): void {
    this.#fire('quit', undefined);
  }

  setAutoStart(enabled: boolean): void {
    this.#fire('set_auto_start', { enabled });
  }

  setShowDockIcon(show: boolean): void {
    this.#fire('set_show_dock_icon', { show });
  }

  /**
   * The data the last Electron release exported for this app, as
   * `{ indexedDB, localStorage }` JSON, until `finishMigration` is called.
   */
  pendingMigration(): Promise<string | null> {
    if (!bridge) return Promise.resolve(null);

    return bridge.call('pending_migration', undefined);
  }

  finishMigration(): Promise<void> {
    return this.#call('finish_migration', undefined);
  }

  /**
   * Share links that arrived before the app was listening, such as the one
   * it was launched with. From this call on, links arrive as
   * `openSharedPalette` events instead.
   */
  async takeSharedPalettes(): Promise<string[]> {
    return (await this.#call('take_shared_palettes', undefined)) ?? [];
  }

  #call<C extends Command>(
    command: C,
    args: NativeCommands[C]['args']
  ): Promise<NativeCommands[C]['returns']> {
    if (!bridge) {
      return Promise.reject(new Error(`${command} requires the native app`));
    }

    return bridge.call(command, args);
  }

  #fire<C extends Command>(command: C, args: NativeCommands[C]['args']): void {
    if (!bridge) return;

    bridge.call(command, args).catch((error: unknown) => {
      console.error(`[platform] ${command} failed`, error);
    });
  }
}
