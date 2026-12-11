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
import { getDBOpenRequest } from '../../utils/get-db-open-request.ts';
import { buildMigrationExport } from '../../utils/migration-export.ts';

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
    const migration = await this.readElectronMigration();
    let failure: unknown;
    let colors: string | undefined;

    if (migration) {
      try {
        colors = this.applyElectronSettings(migration);
      } catch (error) {
        failure = error;
      }
    }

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
      if (colors) {
        await this.data.restoreBackup(colors).catch((error: unknown) => {
          failure = error;
        });
      }
      await this.finishElectronMigration(failure);
    }

    await this.data.synchronize();

    if (this.platform.exportsMigration && !isTesting()) {
      this.platform.on('exportMigration', () => void this.exportForTauri());
      void this.exportForTauri();
    }
  }

  /**
   * Leaves everything for the Tauri app that replaces this Electron one. It
   * runs at launch, and again when the main process asks before quitting or
   * installing the update, so the export holds the latest changes.
   */
  private async exportForTauri(): Promise<void> {
    try {
      const database = await new Promise<IDBDatabase>((resolve, reject) => {
        const request = getDBOpenRequest();
        request.onsuccess = () => resolve(request.result);
        request.onerror = () =>
          reject(request.error ?? new Error('open failed'));
      });

      try {
        this.platform.writeMigration(
          await buildMigrationExport(database, window.localStorage)
        );
      } finally {
        database.close();
      }
    } catch (error) {
      console.error('[Migration] Could not export for the new app:', error);
    }
  }

  /**
   * What the final Electron release exported, if this is the first launch
   * since. A read that fails leaves it for the next launch.
   */
  private readElectronMigration(): Promise<string | null> {
    return this.platform.pendingMigration().catch((error: unknown) => {
      console.error('[Migration] Could not read the Electron export:', error);
      return null;
    });
  }

  /**
   * Restores the exported settings before anything reads them, and returns
   * the colors and palettes to restore once Orbit is ready. Throws without
   * writing anything if a stored setting is not valid JSON, since
   * ember-local-storage would throw on every later read of it.
   */
  private applyElectronSettings(json: string): string | undefined {
    const migration = JSON.parse(json) as ElectronMigration;
    const entries = migration.localStorage ?? {};

    const parsed = new Map<string, Record<string, unknown>>();
    for (const [key, value] of Object.entries(entries)) {
      if (!key.startsWith('storage:')) continue;
      const stored = JSON.parse(value) as unknown;
      if (typeof stored !== 'object' || stored === null) {
        throw new Error(`${key} is not a stored object.`);
      }
      parsed.set(key, stored as Record<string, unknown>);
    }

    for (const [key, value] of Object.entries(entries)) {
      window.localStorage.setItem(key, value);
    }

    // ember-local-storage caches storage objects, so a loaded one would not
    // see the raw write above.
    const settings = parsed.get('storage:settings');
    if (settings) {
      this.settings.setProperties(settings);

      // The native side owns this one and would overwrite the migrated
      // value with its own default.
      if (typeof settings['showDockIcon'] === 'boolean') {
        this.platform.setShowDockIcon(settings['showDockIcon']);
      }
    }

    return migration.indexedDB;
  }

  /**
   * Marks the export handled, so a failure isn't retried over data saved
   * since. The user retries by hand instead: the export stays on disk as
   * swach-migration.imported.json, or under its old name if renaming it
   * failed, and Settings > Data restores either.
   */
  private async finishElectronMigration(failure: unknown): Promise<void> {
    await this.platform.finishMigration().catch((error: unknown) => {
      console.error('[Migration] Could not mark the export imported:', error);
    });

    if (failure) {
      console.error('[Migration] Could not load data from Electron:', failure);
      this.flashMessages.danger(
        'Some colors from the previous version of Swach could not be imported. To try again, restore swach-migration.imported.json, or swach-migration.json if that is missing, from the Swach settings folder in Settings > Data.',
        { sticky: true }
      );
    }
  }
}
