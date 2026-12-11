import { module, test } from 'qunit';

import { buildMigrationExport } from 'Swach/utils/migration-export';
import { parseBackup } from 'Swach/utils/replace-database';

const NAME = 'swach-migration-export-test';

function request<T>(req: IDBRequest<T>): Promise<T> {
  return new Promise((resolve, reject) => {
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error ?? new Error('request failed'));
  });
}

module('Unit | Utility | migration-export', function (hooks) {
  let database: IDBDatabase;

  hooks.beforeEach(async function () {
    await request(indexedDB.deleteDatabase(NAME));
    const open = indexedDB.open(NAME, 1);
    open.onupgradeneeded = () => {
      open.result.createObjectStore('palette', { keyPath: 'id' });
      open.result.createObjectStore('color', { keyPath: 'id' });
    };
    database = await request(open);
    const seed = database.transaction(['palette', 'color'], 'readwrite');
    seed.objectStore('palette').add({ id: 'p', type: 'palette' });
    seed.objectStore('color').add({
      id: 'c',
      type: 'color',
      attributes: { createdAt: new Date('2024-05-01T00:00:00.000Z') },
    });
    await new Promise((resolve) => (seed.oncomplete = resolve));
  });

  hooks.afterEach(async function () {
    database.close();
    await request(indexedDB.deleteDatabase(NAME));
  });

  test('is read back by the Tauri app the way it was saved', async function (assert) {
    const storage = new Map([['storage:settings', '{"userTheme":"dark"}']]);
    const json = await buildMigrationExport(database, {
      length: storage.size,
      key: (i: number) => [...storage.keys()][i] ?? null,
      getItem: (key: string) => storage.get(key) ?? null,
    } as Storage);

    const exported = JSON.parse(json) as {
      localStorage: Record<string, string>;
    };
    assert.deepEqual(exported.localStorage, {
      'storage:settings': '{"userTheme":"dark"}',
    });

    const backup = parseBackup(json, ['palette', 'color']);
    const [color] = backup['color'] as {
      id: string;
      attributes: { createdAt: unknown };
    }[];

    assert.deepEqual(
      (backup['palette'] as { id: string }[]).map((p) => p.id),
      ['p']
    );
    assert.strictEqual(color?.id, 'c');
    assert.true(color?.attributes.createdAt instanceof Date);
    assert.strictEqual(
      (color?.attributes.createdAt as Date).toISOString(),
      '2024-05-01T00:00:00.000Z'
    );
  });
});
