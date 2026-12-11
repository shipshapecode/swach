import IDBExportImport from 'indexeddb-export-import';

/**
 * What the last Electron release leaves for the Tauri app, which can't read
 * the Electron webview's storage: the database as Settings > Data exports it,
 * and every localStorage entry, so settings and the account login carry over.
 */
export function buildMigrationExport(
  database: IDBDatabase,
  storage: Storage
): Promise<string> {
  return new Promise((resolve, reject) => {
    IDBExportImport.exportToJsonString(
      database,
      (error: Event | null, indexedDB: string) => {
        if (error) {
          reject(new Error('Could not export the database.'));
          return;
        }

        const localStorage: Record<string, string> = {};
        for (let i = 0; i < storage.length; i++) {
          const key = storage.key(i);
          const value = key === null ? null : storage.getItem(key);
          if (key !== null && value !== null) localStorage[key] = value;
        }

        resolve(JSON.stringify({ indexedDB, localStorage }));
      }
    );
  });
}
