use tauri::{AppHandle, Manager};
use tauri_plugin_store::StoreExt;

const FILE: &str = "settings.json";

/// Native settings, stored outside the webview so they are readable before
/// the page loads.
#[derive(Clone, Copy)]
pub enum Setting {
    /// Opens the welcome screen on the first launch.
    FirstRun,
    /// macOS only: show Swach in the Dock as well as the menu bar.
    ShowDockIcon,
    /// The Electron export has been imported, even if it couldn't be
    /// archived afterwards.
    MigrationImported,
}

impl Setting {
    fn key(self) -> &'static str {
        match self {
            Setting::FirstRun => "firstRunV1",
            Setting::ShowDockIcon => "showDockIcon",
            Setting::MigrationImported => "migrationImported",
        }
    }

    fn default(self) -> bool {
        match self {
            Setting::FirstRun => true,
            Setting::ShowDockIcon | Setting::MigrationImported => false,
        }
    }

    pub fn get(self, app: &AppHandle) -> bool {
        app.store(FILE)
            .ok()
            .and_then(|store| store.get(self.key()))
            .and_then(|value| value.as_bool())
            .unwrap_or(self.default())
    }

    pub fn set(self, app: &AppHandle, value: bool) -> Result<(), String> {
        let store = app.store(FILE).map_err(|e| e.to_string())?;
        store.set(self.key(), value);
        store.save().map_err(|e| e.to_string())
    }
}

/// Whether the store's file exists but can't be read. The store plugin then
/// starts empty, so every setting reads as its default.
pub fn unreadable(app: &AppHandle) -> bool {
    let Ok(dir) = app.path().app_data_dir() else {
        return true;
    };
    match std::fs::read(dir.join(FILE)) {
        Ok(bytes) => serde_json::from_slice::<serde_json::Value>(&bytes).is_err(),
        Err(error) => error.kind() != std::io::ErrorKind::NotFound,
    }
}

/// Starts each test run from the defaults, so a setting one run changes
/// can't reach the next.
#[cfg(feature = "test-harness")]
pub fn reset(app: &AppHandle) -> Result<(), String> {
    let store = app.store(FILE).map_err(|e| e.to_string())?;
    store.clear();
    store.save().map_err(|e| e.to_string())
}
