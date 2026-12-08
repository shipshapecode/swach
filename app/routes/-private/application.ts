import { getOwner } from '@ember/owner';
import Route from '@ember/routing/route';
import type Router from '@ember/routing/router-service';
import { service } from '@ember/service';

import type FlashMessageService from 'ember-cli-flash/services/flash-messages';
import { storageFor } from 'ember-local-storage';
import { setupOrbit } from 'ember-orbit';

import { isTesting } from '@embroider/macros';

import type DataService from '../../services/data.ts';
import type PlatformService from '../../services/platform.ts';
import type Session from '../../services/session.ts';
import type { SettingsStorage } from '../../storages/settings.ts';

const dataModels = import.meta.glob('../../data-models/*.{js,ts}', {
  eager: true,
});
const dataSources = import.meta.glob('../../data-sources/*.{js,ts}', {
  eager: true,
});
const dataStrategies = import.meta.glob('../../data-strategies/*.{js,ts}', {
  eager: true,
});

interface ElectronMigration {
  indexedDB?: string;
  localStorage?: Record<string, string>;
}

export default class ApplicationRoute extends Route {
  @service declare data: DataService;
  @service declare flashMessages: FlashMessageService;
  @service declare platform: PlatformService;
  @service declare router: Router;
  @service declare session: Session;

  @storageFor('settings') settings!: SettingsStorage;

  async beforeModel(): Promise<void> {
    const migration = await this.takeElectronMigration();

    if (!isTesting()) {
      const owner = getOwner(this);

      setupOrbit(owner!, {
        ...dataModels,
        ...dataSources,
        ...dataStrategies,
      });
    }

    await this.session.setup();

    await this.data.activate();

    if (migration?.indexedDB) {
      await this.restoreElectronData(migration.indexedDB);
    }

    await this.data.synchronize();
  }

  /**
   * Loads what the final Electron release exported, the first time the Tauri
   * app starts. Settings are restored before anything reads them; the
   * returned colors and palettes are restored once Orbit is ready.
   */
  private async takeElectronMigration(): Promise<ElectronMigration | null> {
    // A read that fails leaves the export where it was, for the next launch.
    const json = await this.platform.takeMigration().catch((error) => {
      console.error('[Migration] Could not read the Electron export:', error);
      return null;
    });
    if (!json) return null;

    try {
      const migration = JSON.parse(json) as ElectronMigration;

      const entries = migration.localStorage ?? {};
      for (const [key, value] of Object.entries(entries)) {
        window.localStorage.setItem(key, value);
      }

      // ember-local-storage caches storage objects, so a loaded one would not
      // see the raw write above.
      const settings = entries['storage:settings'];
      if (settings) {
        const values = JSON.parse(settings) as Record<string, unknown>;
        this.settings.setProperties(values);

        // The native side owns this one and would overwrite the migrated
        // value with its own default.
        if (typeof values['showDockIcon'] === 'boolean') {
          this.platform.setShowDockIcon(values['showDockIcon']);
        }
      }

      return migration;
    } catch (error) {
      this.migrationFailed(error);
      return null;
    }
  }

  private async restoreElectronData(json: string): Promise<void> {
    try {
      await this.data.restoreBackup(json);
    } catch (error) {
      this.migrationFailed(error);
    }
  }

  /**
   * The export is only read once, so the user retries it by hand: it stays on
   * disk as swach-migration.imported.json, which Settings > Data restores.
   */
  private migrationFailed(error: unknown): void {
    console.error('[Migration] Could not load data from Electron:', error);
    this.flashMessages.danger(
      'Some colors from the previous version of Swach could not be imported. To try again, restore swach-migration.imported.json from the Swach settings folder in Settings > Data.',
      { sticky: true }
    );
  }
}
