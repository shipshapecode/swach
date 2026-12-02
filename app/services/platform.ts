import Service from '@ember/service';

export type OsTheme = 'light' | 'dark';
export type PickerTarget = 'global' | 'contrastBg' | 'contrastFg';

interface NativeEvents {
  changeColor: [color: string];
  openContrastChecker: [];
  openSharedPalette: [query: string];
  pickContrastBgColor: [color: string];
  pickContrastFgColor: [color: string];
  setTheme: [theme: OsTheme];
  undoRedo: [type: 'undo' | 'redo'];
}

const pickerChannels: Record<PickerTarget, string> = {
  global: 'launchPicker',
  contrastBg: 'launchContrastBgPicker',
  contrastFg: 'launchContrastFgPicker',
};

const bridge = typeof window === 'undefined' ? undefined : window.electronAPI;

export const isNativeApp = bridge !== undefined;
export const nativeOs = bridge?.platform;

export default class PlatformService extends Service {
  readonly isNative = isNativeApp;
  readonly os = nativeOs;

  on<E extends keyof NativeEvents>(
    event: E,
    handler: (...args: NativeEvents[E]) => void
  ): () => void {
    if (!bridge) return () => {};

    const subscription = bridge.ipcRenderer.on(
      event,
      handler as (...args: unknown[]) => void
    );

    return () => bridge.ipcRenderer.off(event, subscription);
  }

  checkForUpdates(): void {
    bridge?.ipcRenderer.send('checkForUpdates');
  }

  copyToClipboard(text: string): void {
    bridge?.ipcRenderer.send('copyColorToClipboard', text);
  }

  exportData(json: string): void {
    bridge?.ipcRenderer.send('exportData', json);
  }

  getAppVersion(): Promise<string> {
    return this.#invoke('getAppVersion');
  }

  getOsTheme(): Promise<OsTheme> {
    return this.#invoke('getShouldUseDarkColors');
  }

  getShowDockIcon(): Promise<boolean> {
    return this.#invoke('getStoreValue', 'showDockIcon');
  }

  importData(): Promise<string | null> {
    return this.#invoke('importData');
  }

  launchPicker(target: PickerTarget = 'global'): void {
    bridge?.ipcRenderer.send(pickerChannels[target]);
  }

  openExternal(url: string): void {
    void bridge?.ipcRenderer.invoke('open-external', url);
  }

  quit(): void {
    bridge?.ipcRenderer.send('exitApp');
  }

  setAutoStart(enabled: boolean): void {
    bridge?.ipcRenderer.send('enableDisableAutoStart', enabled);
  }

  setShowDockIcon(show: boolean): void {
    bridge?.ipcRenderer.send('setShowDockIcon', show);
  }

  #invoke<T>(channel: string, ...args: unknown[]): Promise<T> {
    if (!bridge) {
      return Promise.reject(new Error(`${channel} requires the native app`));
    }

    return bridge.ipcRenderer.invoke(channel, ...args) as Promise<T>;
  }
}
