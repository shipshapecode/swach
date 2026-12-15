use tauri::AppHandle;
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
}

impl Setting {
    fn key(self) -> &'static str {
        match self {
            Setting::FirstRun => "firstRunV1",
            Setting::ShowDockIcon => "showDockIcon",
        }
    }

    fn default(self) -> bool {
        match self {
            Setting::FirstRun => true,
            Setting::ShowDockIcon => false,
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

/// Starts each test run from the defaults, so a setting one run changes
/// can't reach the next.
#[cfg(feature = "test-harness")]
pub fn reset(app: &AppHandle) -> Result<(), String> {
    let store = app.store(FILE).map_err(|e| e.to_string())?;
    store.clear();
    store.save().map_err(|e| e.to_string())
}
