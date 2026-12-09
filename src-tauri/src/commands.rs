use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{AppHandle, Manager, State, WebviewWindow};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_opener::OpenerExt;

use crate::events::{OsTheme, PickerTarget, SharedPaletteLinks};
use crate::menubar;
use crate::picker::{self, PickerInput};
use crate::settings::Setting;

#[tauri::command]
pub fn app_version(app: AppHandle) -> String {
    app.package_info().version.to_string()
}

#[tauri::command]
pub async fn check_for_updates(app: AppHandle) {
    crate::updater::check_now(&app).await;
}

#[tauri::command]
pub fn copy_to_clipboard(app: AppHandle, text: String) -> Result<(), String> {
    app.clipboard().write_text(text).map_err(|e| e.to_string())
}

/// Saves into the Downloads folder without a prompt, as the Electron app did.
#[tauri::command]
pub fn export_data(app: AppHandle, json: String) -> Result<(), String> {
    let downloads = app.path().download_dir().map_err(|e| e.to_string())?;
    std::fs::write(unused_path(&downloads, "swach-data", "json"), json).map_err(|e| e.to_string())
}

fn unused_path(dir: &std::path::Path, stem: &str, extension: &str) -> PathBuf {
    std::iter::once(format!("{stem}.{extension}"))
        .chain((1..).map(|n| format!("{stem} ({n}).{extension}")))
        .map(|name| dir.join(name))
        .find(|path| !path.exists())
        .expect("an unbounded iterator always finds a free name")
}

#[tauri::command]
pub async fn import_data(app: AppHandle) -> Result<Option<String>, String> {
    let _dialog = menubar::dialog_open(&app);
    let picked = app
        .dialog()
        .file()
        .add_filter("Swach data", &["json"])
        .blocking_pick_file();

    let Some(path) = picked else { return Ok(None) };
    let path = path.into_path().map_err(|e| e.to_string())?;
    std::fs::read_to_string(path)
        .map(Some)
        .map_err(|e| e.to_string())
}

/// Whether the export the last Electron release left behind still needs
/// importing. Decided once at startup, before anything writes the settings
/// store, so a store that can't be read is seen as unknown rather than as
/// the defaults it is about to be overwritten with.
pub struct Migration(AtomicBool);

impl Migration {
    /// `store_unreadable` comes from `settings::unreadable`. The import may
    /// already have run, so it is skipped, and recorded again before the
    /// store's next save drops the lost marker for good.
    pub fn detect(app: &AppHandle, store_unreadable: bool) -> Self {
        let exported =
            migration_dir(app).is_ok_and(|dir| dir.join("swach-migration.json").exists());
        if exported && store_unreadable {
            let _ = Setting::MigrationImported.set(app, true);
        }
        let imported = store_unreadable || Setting::MigrationImported.get(app);
        Migration(AtomicBool::new(exported && !imported))
    }

    /// Whether an Electron user is moving over, who has already been through
    /// the welcome screen.
    pub fn pending(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

/// Data the last Electron release left behind for this app, until
/// `finish_migration` marks it handled.
///
/// The Electron app keeps its data in its own webview, so its final release
/// exports everything to `<config dir>/Swach/swach-migration.json` (Electron's
/// userData folder) before handing over.
#[tauri::command]
pub fn pending_migration(
    app: AppHandle,
    migration: State<'_, Migration>,
) -> Result<Option<String>, String> {
    if !migration.pending() {
        return Ok(None);
    }
    match std::fs::read_to_string(migration_dir(&app)?.join("swach-migration.json")) {
        Ok(contents) => Ok(Some(contents)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.to_string()),
    }
}

/// Called once the import has run, whether it worked or not, so an import
/// that fails is not repeated over data saved since. Only a launch that dies
/// mid-import reads the export again.
///
/// It is recorded twice, in the settings store and by renaming the export,
/// because either can fail (a read-only folder, or a lock from antivirus on
/// Windows) and a replay would overwrite colors saved since. The renamed
/// file is also what Settings > Data restores by hand.
#[tauri::command]
pub fn finish_migration(app: AppHandle, migration: State<'_, Migration>) -> Result<(), String> {
    migration.0.store(false, Ordering::SeqCst);
    let marked = Setting::MigrationImported.set(&app, true);
    let dir = migration_dir(&app)?;
    let archived = std::fs::rename(
        dir.join("swach-migration.json"),
        dir.join("swach-migration.imported.json"),
    )
    .map_err(|e| e.to_string());
    match (marked, archived) {
        (Err(marking), Err(archiving)) => Err(format!("{marking}; {archiving}")),
        _ => Ok(()),
    }
}

fn migration_dir(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app
        .path()
        .config_dir()
        .map_err(|e| e.to_string())?
        .join("Swach"))
}

/// Share links that arrived before the page could listen for them, such as
/// the one Swach was launched with. Later links are emitted as
/// `openSharedPalette` instead.
#[tauri::command]
pub fn take_shared_palettes(links: State<'_, SharedPaletteLinks>) -> Vec<String> {
    links.take()
}

#[tauri::command]
pub fn launch_picker(app: AppHandle, target: PickerTarget) {
    picker::launch(&app, target);
}

/// WKWebView and WebKitGTK don't show the web Notification API's
/// notifications, so the app sends them natively.
#[tauri::command]
pub fn notify(app: AppHandle, title: String, body: String) -> Result<(), String> {
    app.notification()
        .builder()
        .title(title)
        .body(body)
        .show()
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn open_external(app: AppHandle, url: String) -> Result<(), String> {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err(format!("refusing to open {url}"));
    }
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn os_theme(window: WebviewWindow) -> OsTheme {
    window.theme().map_or(OsTheme::Light, OsTheme::from)
}

#[tauri::command]
pub fn picker_input(app: AppHandle, input: PickerInput) {
    picker::handle_input(&app, input);
}

#[tauri::command]
pub fn quit(app: AppHandle) {
    app.exit(0);
}

/// Login items only change in release builds, so development and test runs
/// never register themselves to start at login.
#[tauri::command]
pub fn set_auto_start(app: AppHandle, enabled: bool) -> Result<(), String> {
    if cfg!(debug_assertions) {
        return Ok(());
    }

    let autostart = app.autolaunch();
    let result = if enabled {
        autostart.enable()
    } else {
        autostart.disable()
    };
    result.map_err(|e| e.to_string())
}

#[tauri::command]
pub fn show_dock_icon(app: AppHandle) -> bool {
    Setting::ShowDockIcon.get(&app)
}

#[tauri::command]
pub fn set_show_dock_icon(app: AppHandle, show: bool) -> Result<(), String> {
    Setting::ShowDockIcon.set(&app, show)?;
    crate::apply_dock_icon(&app, show);
    Ok(())
}
