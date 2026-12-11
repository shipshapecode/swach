import Controller from '@ember/controller';
import { action, get } from '@ember/object';
import type Router from '@ember/routing/router-service';
import { service } from '@ember/service';
import { tracked } from '@glimmer/tracking';

import type FlashMessageService from 'ember-cli-flash/services/flash-messages';
import { storageFor } from 'ember-local-storage';
import { orbit, type Store } from 'ember-orbit';

import type { RecordSchema } from '@orbit/records';

import type { SelectedColorModel } from '../components/rgb-input.gts';
import type ColorModel from '../data-models/color.ts';
import type ColorUtils from '../services/color-utils.ts';
import type DataService from '../services/data.ts';
import type PlatformService from '../services/platform.ts';
import type Session from '../services/session.ts';
import type UndoManager from '../services/undo-manager.ts';
import type { SettingsStorage, themes } from '../storages/settings.ts';

export default class ApplicationController extends Controller {
  @orbit declare dataSchema: RecordSchema;
  @orbit declare store: Store;

  @service declare colorUtils: ColorUtils;
  @service declare data: DataService;
  @service declare platform: PlatformService;
  @service flashMessages!: FlashMessageService;
  @service declare router: Router;
  @service declare session: Session;
  @service declare undoManager: UndoManager;

  @storageFor('settings') settings!: SettingsStorage;

  #unsubscribers: (() => void)[] = [];

  @tracked colorPickerColor?: SelectedColorModel;
  @tracked colorPickerIsShown = false;

  get hasLoggedInBeforeAndIsAuthenticated() {
    // eslint-disable-next-line ember/no-get
    const userHasLoggedInBefore = get(this.settings, 'userHasLoggedInBefore');

    return (
      !userHasLoggedInBefore ||
      (userHasLoggedInBefore && this.session.isAuthenticated)
    );
  }

  get isContrastRoute() {
    return this.router.currentRouteName === 'contrast';
  }

  get isKulerRoute() {
    return this.router.currentRouteName === 'kuler';
  }

  get isPalettesRoute() {
    return this.router.currentRouteName === 'palettes';
  }

  get isSettingsRoute() {
    return this.router.currentRouteName === 'settings';
  }

  get isWelcomeRoute() {
    return this.router.currentRouteName?.includes('welcome');
  }

  get showColorWheel() {
    return (
      this.hasLoggedInBeforeAndIsAuthenticated &&
      !this.isContrastRoute &&
      !this.isSettingsRoute &&
      !this.isWelcomeRoute
    );
  }

  get showEyedropperIcon() {
    return (
      this.hasLoggedInBeforeAndIsAuthenticated &&
      !this.isContrastRoute &&
      !this.isSettingsRoute &&
      !this.isWelcomeRoute
    );
  }

  get theme(): themes {
    const userTheme = this.settings.get('userTheme');
    const OSTheme = this.settings.get('osTheme');

    if (userTheme && userTheme !== 'dynamic') {
      return userTheme;
    }

    return OSTheme || 'light';
  }

  constructor() {
    super(...arguments);

    if (this.platform.isNative) {
      this.#unsubscribers.push(
        this.platform.on('changeColor', (color) => {
          void this.addPickedColor(color);
        }),
        this.platform.on('openContrastChecker', () => {
          this.router.transitionTo('contrast');
        }),
        this.platform.on('openSharedPalette', (query) => {
          void this.openSharedPalette(query);
        }),
        this.platform.on('setTheme', (theme) => {
          this.settings.set('osTheme', theme);
        })
      );

      void this.platform.takeSharedPalettes().then(async (queries) => {
        for (const query of queries) await this.openSharedPalette(query);
      });

      this.platform.setAutoStart(this.settings.get('openOnStartup'));

      void this.platform.getShowDockIcon().then((showDockIcon) => {
        this.settings.set('showDockIcon', showDockIcon);
      });

      void this.platform.getOsTheme().then((theme) => {
        this.settings.set('osTheme', theme);
      });
    }
  }

  willDestroy(): void {
    super.willDestroy();
    this.#unsubscribers.forEach((unsubscribe) => unsubscribe());
  }

  async addPickedColor(color: string): Promise<void> {
    const addedColor = await this.addColor(color);

    if (addedColor) {
      await this.colorUtils.copyColorToClipboard(addedColor);
    }
  }

  async openSharedPalette(query: string): Promise<void> {
    try {
      const data = JSON.parse(decodeURIComponent(query)) as {
        colors?: { name: string; hex: string }[];
        name?: string;
      };

      await this.createPalette(data?.name ?? 'Palette', data?.colors ?? []);
    } catch (error) {
      console.error('[Share] Could not open a shared palette:', error);
      this.flashMessages.danger('A shared palette could not be opened.');
    }
  }

  @action
  async addColor(color: string): Promise<ColorModel | undefined> {
    const { colorHistory } = this.data;

    if (colorHistory) {
      const colorPOJO = this.colorUtils.createColorPOJO(
        color,
        this.dataSchema.generateId('color')
      );

      delete colorPOJO.attributes.hex;

      const [colorModel] = await this.store.update<[ColorModel]>((t) => [
        t.addRecord(colorPOJO),
        t.addToRelatedRecords(colorHistory, 'colors', {
          type: 'color',
          id: String(colorPOJO.id),
        }),
      ]);

      this.undoManager.setupUndoRedo();

      return colorModel;
    }
  }

  @action
  checkForUpdates(): void {
    this.platform.checkForUpdates();
  }

  @action
  async createPalette(
    paletteName: string,
    colors: { name: string; hex: string }[]
  ): Promise<void> {
    this.router.transitionTo('palettes');

    const colorPOJOs = colors.map((c) => {
      const colorPOJO = this.colorUtils.createColorPOJO(
        c.hex,
        this.dataSchema.generateId('color')
      );

      delete colorPOJO.attributes.hex;

      return colorPOJO;
    });
    const colorsList = colorPOJOs.map((c) => ({ type: c.type, id: c.id }));

    await this.store.update((t) => [
      ...colorPOJOs.map((c) => t.addRecord(c)),
      t.addRecord({
        type: 'palette',
        id: this.dataSchema.generateId('palette'),
        name: paletteName,
        colorOrder: colorsList,
        colors: colorsList,
        createdAt: new Date(),
        index: 0,
        isColorHistory: false,
        isFavorite: false,
        isLocked: false,
      }),
    ]);

    this.undoManager.setupUndoRedo();
  }

  @action
  enableDisableAutoStart(event: Event): void {
    this.platform.setAutoStart((<HTMLInputElement>event.target).checked);
  }

  @action
  exitApp(): void {
    this.platform.quit();
  }

  @action
  launchPicker(): void {
    this.platform.launchPicker();
  }

  @action
  toggleColorPickerIsShown(color?: SelectedColorModel): void {
    if (color?.hex) {
      this.colorPickerColor = color;
    }

    this.colorPickerIsShown = !this.colorPickerIsShown;
  }

  @action
  toggleShowDockIcon(event: Event): void {
    const showDockIcon = (<HTMLInputElement>event.target).checked;

    this.settings.set('showDockIcon', showDockIcon);
    this.platform.setShowDockIcon(showDockIcon);
  }
}

// DO NOT DELETE: this is how TypeScript knows how to look up your controllers.
declare module '@ember/controller' {
  interface Registry {
    application: ApplicationController;
  }
}
