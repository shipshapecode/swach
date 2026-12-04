import { on } from '@ember/modifier';
import { service } from '@ember/service';
import Component from '@glimmer/component';
import { tracked } from '@glimmer/tracking';

import type FlashMessageService from 'ember-cli-flash/services/flash-messages';
import { storageFor } from 'ember-local-storage';
import set from 'ember-set-helper/helpers/set';

import IDBExportImport from 'indexeddb-export-import';

import ChevronLeft from '../icons/chevron-left.svg?unsafe-inline';
import type DataService from '../services/data.ts';
import type PlatformService from '../services/platform.ts';
import type { SettingsStorage } from '../storages/settings.ts';
import { getDBOpenRequest } from '../utils/get-db-open-request.ts';
import LoadingButton from './loading-button.gts';
import OptionsMenu from './options-menu.gts';

export default class SettingsData extends Component {
  <template>
    <div class="p-4 h-full">
      <h6 class="font-semibold mb-2 text-heading text-sm">
        Formats
      </h6>

      <p class="text-sm">
        This determines the default color format that gets copied to the
        clipboard.
      </p>

      <OptionsMenu
        data-test-settings-format-dropdown
        class="my-4 w-full"
        @optionsClasses="divide-y divide-alt p-0! w-full"
        @triggerClasses="bg-menu font-medium inline-flex justify-between px-4 py-2 rounded-md text-sm text-menu-text w-full focus:outline-hidden"
      >
        <:trigger>
          {{this.settings.defaultColorFormat}}

          <div class="bg-btn-bg-secondary p-1 rounded-full">
            <ChevronLeft class="h-3 w-3 -rotate-90" />
          </div>
        </:trigger>
        <:content>
          {{#each this.colorFormats as |format|}}
            <button
              data-test-format-option={{format}}
              class="px-4 py-2 text-left text-sm transition-colors w-full hover:text-menu-text-hover"
              type="button"
              {{on "click" (set this.settings "defaultColorFormat" format)}}
            >
              {{format}}
            </button>
          {{/each}}
        </:content>
      </OptionsMenu>

      <div class="mb-16">
        <h6 class="font-semibold mb-2 mt-4 text-heading text-sm">
          Data management
        </h6>

        <LoadingButton
          data-test-export-swatches-button
          class="mb-2"
          @loading={{this.isExporting}}
          @onClick={{this.exportIndexedDB}}
        >
          Backup swatches
        </LoadingButton>

        <LoadingButton
          data-test-import-swatches-button
          @loading={{this.isImporting}}
          @onClick={{this.importIndexedDB}}
        >
          Restore from backup
        </LoadingButton>
      </div>
    </div>
  </template>

  @service declare data: DataService;
  @service flashMessages!: FlashMessageService;
  @service declare platform: PlatformService;

  @storageFor('settings') settings!: SettingsStorage;

  colorFormats = ['hex', 'hsl', 'rgba'] as const;
  @tracked isExporting = false;
  @tracked isImporting = false;

  exportIndexedDB = () => {
    if (this.platform.isNative) {
      this.isExporting = true;

      const DBOpenRequest = getDBOpenRequest();

      DBOpenRequest.onsuccess = () => {
        const idbDatabase = DBOpenRequest.result;

        IDBExportImport.exportToJsonString(
          idbDatabase,
          (err: Event | null, jsonString: string) => {
            if (err) {
              this.flashMessages.danger('An error occurred.');

              console.error(err);
            } else {
              this.platform.exportData(jsonString);
              this.flashMessages.success(
                'Export saved to downloads directory.'
              );
            }

            idbDatabase.close();
            this.isExporting = false;
          }
        );
      };
    }
  };

  importIndexedDB = async () => {
    if (!this.platform.isNative) return;

    this.isImporting = true;

    try {
      const json = await this.platform.importData();

      if (json) {
        await this.data.restoreBackup(json);
        this.flashMessages.success('Data successfully replaced.');
      }
    } catch (error) {
      this.flashMessages.danger('An error occurred.');
      console.error(error);
    } finally {
      this.isImporting = false;
    }
  };
}
