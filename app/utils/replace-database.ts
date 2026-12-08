/** Records per object store, as Settings > Data exports them. */
export type Backup = Record<string, unknown[]>;

/**
 * Reads a Settings > Data backup, or the `indexedDB` part of an Electron
 * migration export. Throws unless it has records for at least one of
 * `storeNames`, so a file that isn't a backup is never restored.
 */
export function parseBackup(json: string, storeNames: string[]): Backup {
  let backup = JSON.parse(json) as unknown;

  if (isObject(backup) && typeof backup['indexedDB'] === 'string') {
    backup = JSON.parse(backup['indexedDB']) as unknown;
  }

  if (
    !isObject(backup) ||
    !Object.values(backup).every(Array.isArray) ||
    !storeNames.some((name) => name in backup)
  ) {
    throw new Error('This file is not a Swach backup.');
  }

  return backup as Backup;
}

/**
 * Replaces every object store's records with the backup's in one
 * transaction. If any record fails to save, the transaction aborts and the
 * existing data stays as it was.
 */
export function replaceDatabase(
  database: IDBDatabase,
  backup: Backup
): Promise<void> {
  return new Promise((resolve, reject) => {
    const storeNames = Array.from(database.objectStoreNames);
    const transaction = database.transaction(storeNames, 'readwrite');

    transaction.oncomplete = () => resolve();
    transaction.onabort = () =>
      reject(transaction.error ?? new Error('The restore was aborted.'));

    for (const name of storeNames) {
      const store = transaction.objectStore(name);
      store.clear();
      for (const record of backup[name] ?? []) {
        store.add(record);
      }
    }
  });
}

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}
