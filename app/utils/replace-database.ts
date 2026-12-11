/** Records per object store, as Settings > Data exports them. */
export type Backup = Record<string, unknown[]>;

/**
 * Reads a Settings > Data backup, or the `indexedDB` part of an Electron
 * migration export, into the records the database holds. Throws unless it
 * has records for at least one of `storeNames`, so a file that isn't a
 * backup is never restored.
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

  for (const records of Object.values(backup as Backup)) {
    records.forEach(reviveRecord);
  }

  return backup as Backup;
}

/**
 * Puts a record back in the form the app stores. JSON turns `createdAt` into
 * a string, which Orbit rejects when it loads the database, and `hex` is
 * computed rather than stored.
 */
function reviveRecord(record: unknown): void {
  if (!isObject(record) || !isObject(record['attributes'])) return;

  const attributes = record['attributes'];
  delete attributes['hex'];
  if (typeof attributes['createdAt'] === 'string') {
    attributes['createdAt'] = new Date(attributes['createdAt']);
  }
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

    // `add` throws synchronously for a record it can't key, and that alone
    // doesn't abort the transaction: the queued clears would still commit.
    try {
      for (const name of storeNames) {
        const store = transaction.objectStore(name);
        store.clear();
        for (const record of backup[name] ?? []) {
          store.add(record);
        }
      }
    } catch (error) {
      transaction.onabort = null;
      transaction.abort();
      reject(error instanceof Error ? error : new Error(String(error)));
    }
  });
}

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}
