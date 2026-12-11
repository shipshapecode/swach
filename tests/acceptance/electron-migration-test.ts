import { visit } from '@ember/test-helpers';
import { module, test } from 'qunit';
import sinon from 'sinon';

import type DataService from 'Swach/services/data';
import type PlatformService from 'Swach/services/platform';

import { resetStorage } from '../helpers';
import { setupApplicationTest } from '../helpers/index';

module('Acceptance | electron migration', function (hooks) {
  setupApplicationTest(hooks);
  resetStorage(hooks);

  test('restores the settings and data the Electron app exported', async function (assert) {
    const platform = this.owner.lookup('service:platform') as PlatformService;
    const data = this.owner.lookup('service:data') as DataService;
    const exported = '{"color":[],"palette":[]}';

    sinon.stub(platform, 'pendingMigration').resolves(
      JSON.stringify({
        indexedDB: exported,
        localStorage: {
          'storage:settings': JSON.stringify({
            showDockIcon: true,
            userTheme: 'dark',
          }),
        },
      })
    );
    const restoreBackup = sinon.stub(data, 'restoreBackup').resolves();
    const finishMigration = sinon.stub(platform, 'finishMigration').resolves();
    const setShowDockIcon = sinon.stub(platform, 'setShowDockIcon');

    await visit('/settings');

    assert.true(restoreBackup.calledOnceWithExactly(exported));
    assert.true(finishMigration.calledOnce);
    assert.true(setShowDockIcon.calledOnceWithExactly(true));
    assert.dom('[data-test-settings-select-theme="dark"]').isChecked();
  });

  test('explains how to retry when the restore fails', async function (assert) {
    const platform = this.owner.lookup('service:platform') as PlatformService;
    const data = this.owner.lookup('service:data') as DataService;

    sinon
      .stub(platform, 'pendingMigration')
      .resolves(JSON.stringify({ indexedDB: '{}', localStorage: {} }));
    sinon.stub(data, 'restoreBackup').rejects(new Error('restore failed'));
    const finishMigration = sinon.stub(platform, 'finishMigration').resolves();

    await visit('/settings');

    assert.dom('[data-test-settings-menu]').exists();
    assert.true(finishMigration.calledOnce, 'not retried over newer data');
    assert.dom('main').includesText('swach-migration.imported.json');
  });

  test('keeps the current settings when the exported ones are corrupt', async function (assert) {
    const platform = this.owner.lookup('service:platform') as PlatformService;
    const data = this.owner.lookup('service:data') as DataService;

    sinon.stub(platform, 'pendingMigration').resolves(
      JSON.stringify({
        indexedDB: '{}',
        localStorage: {
          'storage:settings': 'not json',
          'storage:migration-test': '{}',
        },
      })
    );
    const restoreBackup = sinon.stub(data, 'restoreBackup').resolves();
    const finishMigration = sinon.stub(platform, 'finishMigration').resolves();

    await visit('/settings');

    assert.notStrictEqual(
      window.localStorage.getItem('storage:settings'),
      'not json'
    );
    assert.strictEqual(
      window.localStorage.getItem('storage:migration-test'),
      null
    );
    assert.false(restoreBackup.called);
    assert.true(finishMigration.calledOnce);
    assert.dom('[data-test-settings-menu]').exists();
    assert.dom('main').includesText('swach-migration.imported.json');
  });

  test('boots normally when there is nothing to migrate', async function (assert) {
    const platform = this.owner.lookup('service:platform') as PlatformService;
    const data = this.owner.lookup('service:data') as DataService;

    sinon.stub(platform, 'pendingMigration').resolves(null);
    const restoreBackup = sinon.stub(data, 'restoreBackup').resolves();
    const finishMigration = sinon.stub(platform, 'finishMigration').resolves();

    await visit('/settings');

    assert.false(restoreBackup.called);
    assert.false(finishMigration.called);
    assert.dom('[data-test-settings-menu]').exists();
  });
});
