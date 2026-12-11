import { module, test } from 'qunit';

import { parseBackup, replaceDatabase } from 'Swach/utils/replace-database';

const NAME = 'swach-replace-database-test';

function request<T>(req: IDBRequest<T>): Promise<T> {
  return new Promise((resolve, reject) => {
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error ?? new Error('request failed'));
  });
}

async function openSeeded(): Promise<IDBDatabase> {
  await request(indexedDB.deleteDatabase(NAME));
  const open = indexedDB.open(NAME, 1);
  open.onupgradeneeded = () => {
    open.result.createObjectStore('palette', { keyPath: 'id' });
    open.result.createObjectStore('color', { keyPath: 'id' });
  };
  const database = await request(open);
  const seed = database.transaction(['palette', 'color'], 'readwrite');
  seed.objectStore('palette').add({ id: 'kept', name: 'Existing' });
  seed.objectStore('color').add({ id: 'red' });
  await new Promise((resolve) => (seed.oncomplete = resolve));
  return database;
}

async function ids(database: IDBDatabase, store: string): Promise<string[]> {
  const records = await request(
    database.transaction(store).objectStore(store).getAll()
  );
  return (records as { id: string }[]).map((r) => r.id).sort();
}

module('Unit | Utility | replace-database', function (hooks) {
  let database: IDBDatabase;

  hooks.beforeEach(async function () {
    database = await openSeeded();
  });

  hooks.afterEach(async function () {
    database.close();
    await request(indexedDB.deleteDatabase(NAME));
  });

  test('replaces every store with the backup', async function (assert) {
    await replaceDatabase(database, {
      palette: [{ id: 'restored' }],
      color: [],
    });

    assert.deepEqual(await ids(database, 'palette'), ['restored']);
    assert.deepEqual(await ids(database, 'color'), []);
  });

  test('keeps the existing data when a record fails to save', async function (assert) {
    await assert.rejects(
      replaceDatabase(database, {
        palette: [{ id: 'dup' }, { id: 'dup' }],
      })
    );

    assert.deepEqual(await ids(database, 'palette'), ['kept']);
    assert.deepEqual(await ids(database, 'color'), ['red']);
  });

  test('keeps the existing data when a record has no key', async function (assert) {
    await assert.rejects(
      replaceDatabase(database, { palette: [{ id: 'new' }], color: [{}] })
    );

    assert.deepEqual(await ids(database, 'palette'), ['kept']);
    assert.deepEqual(await ids(database, 'color'), ['red']);
  });

  test('restores dates and drops computed hex values', function (assert) {
    const [color] = parseBackup(
      JSON.stringify({
        color: [
          {
            id: 'c',
            attributes: { createdAt: '2024-05-01T00:00:00.000Z', hex: '#fff' },
          },
        ],
      }),
      ['color']
    )['color'] as { attributes: Record<string, unknown> }[];

    assert.true(color?.attributes['createdAt'] instanceof Date);
    assert.false('hex' in (color?.attributes ?? {}));
  });

  test('reads the indexedDB part of an Electron migration export', function (assert) {
    const inner = JSON.stringify({ palette: [{ id: 'p' }] });

    assert.deepEqual(
      parseBackup(JSON.stringify({ indexedDB: inner, localStorage: {} }), [
        'palette',
      ]),
      { palette: [{ id: 'p' }] }
    );
  });

  test('rejects files that are not backups', function (assert) {
    const stores = ['palette', 'color'];

    for (const json of [
      'not json',
      '{"indexedDB":"not json","localStorage":{}}',
      '[]',
      'null',
      '{}',
      '{"unrelated":[]}',
      '{"palette":{"id":"p"}}',
      '{"color":null}',
    ]) {
      assert.throws(() => parseBackup(json, stores), json);
    }
  });
});
