import { click, currentURL, visit } from '@ember/test-helpers';
import { module, test } from 'qunit';

import { isNativeApp, nativeOs } from 'Swach/services/platform';

import { resetStorage } from '../helpers';
import { setupApplicationTest } from '../helpers/index';

module('Acceptance | settings', function (hooks) {
  setupApplicationTest(hooks);
  resetStorage(hooks, { seed: { source: 'backup', scenario: 'basic' } });

  test('visiting /settings', async function (assert) {
    await visit('/settings');

    assert.strictEqual(currentURL(), '/settings');
  });

  test('settings menu is shown', async function (assert) {
    await visit('/settings');

    assert.dom('[data-test-settings-menu]').exists();
  });

  test('sounds is checked by default', async function (assert) {
    await visit('/settings');

    assert.dom('[data-test-settings-sounds]').isChecked();
  });

  test('theme setting updates when selected', async function (assert) {
    await visit('/settings');
    await click('[data-test-settings-select-theme="light"]');

    const theme = JSON.parse(
      localStorage.getItem('storage:settings')
    ).userTheme;

    assert.strictEqual(theme, 'light');
  });

  if (!isNativeApp) {
    test('ember - has six inputs', async function (assert) {
      await visit('/settings');

      assert.dom('[data-test-settings-menu] input').exists({ count: 6 });
    });
  }

  if (isNativeApp) {
    if (nativeOs === 'darwin') {
      test('electron:darwin - has seven inputs', async function (assert) {
        await visit('/settings');
        assert.dom('[data-test-settings-menu] input').exists({ count: 7 });
      });
    }

    if (nativeOs === 'linux') {
      test('electron:linux - has six inputs', async function (assert) {
        await visit('/settings');
        assert.dom('[data-test-settings-menu] input').exists({ count: 6 });
      });
    }

    test('electron - start on startup is not checked by default', async function (assert) {
      await visit('/settings');
      assert.dom('[data-test-settings-startup]').isNotChecked();
    });
  }
});
