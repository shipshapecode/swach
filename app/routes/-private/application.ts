import { getOwner } from '@ember/owner';
import Route from '@ember/routing/route';
import type Router from '@ember/routing/router-service';
import { service } from '@ember/service';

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

    if (migration) {
      await this.finishElectronMigration(migration);
    }

    await this.data.synchronize();
  }

  /**
   * Loads what the final Electron release exported, the first time the Tauri
   * app starts. Settings are restored before anything reads them; the
   * returned colors and palettes are restored once Orbit is ready.
   */
  private async takeElectronMigration(): Promise<ElectronMigration | null> {
    try {
      const json = await this.platform.pendingMigration();
      if (!json) return null;

      const migration = JSON.parse(json) as ElectronMigration;

      const entries = migration.localStorage ?? {};
      for (const [key, value] of Object.entries(entries)) {
        window.localStorage.setItem(key, value);
      }

      // ember-local-storage caches storage objects, so a loaded one would not
      // see the raw write above.
      const settings = entries['storage:settings'];
      if (settings) {
        this.settings.setProperties(
          JSON.parse(settings) as Record<string, unknown>
        );
      }

      return migration;
    } catch (error) {
      console.error('[Migration] Could not load data from Electron:', error);
      return null;
    }
  }

  /**
   * Restores the colors and palettes, then marks the export imported. If the
   * restore fails the export stays pending, and the next launch tries again.
   */
  private async finishElectronMigration(
    migration: ElectronMigration
  ): Promise<void> {
    try {
      if (migration.indexedDB) {
        await this.data.restoreBackup(migration.indexedDB);
      }
      await this.platform.finishMigration();
    } catch (error) {
      console.error('[Migration] Could not restore data from Electron:', error);
    }
  }
}
