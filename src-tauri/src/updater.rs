use std::time::Duration;

use tauri::AppHandle;
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
use tauri_plugin_updater::UpdaterExt;

const CHECK_EVERY: Duration = Duration::from_secs(30 * 60);

/// Whether this install can replace itself. On Linux only the AppImage can;
/// the snap store and system package managers update the other formats.
fn self_updating() -> bool {
    !cfg!(debug_assertions)
        && (cfg!(not(target_os = "linux")) || std::env::var_os("APPIMAGE").is_some())
}

/// Checks in the background every 30 minutes, as the Electron app did.
pub fn start(app: &AppHandle) {
    if !self_updating() {
        return;
    }

    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            match install_update(&app, false).await {
                Ok(true) => break,
                Ok(false) => {}
                Err(error) => eprintln!("[swach] update check failed: {error}"),
            }
            tokio::time::sleep(CHECK_EVERY).await;
        }
    });
}

/// The Settings "Check for updates" button: reports every outcome.
pub async fn check_now(app: &AppHandle) {
    if !self_updating() {
        message(
            app,
            "Updates",
            "Updates for this version of Swach come from the store or package manager you installed it with.",
        );
        return;
    }

    match install_update(app, true).await {
        Ok(true) => {}
        Ok(false) => message(
            app,
            "Already up to date",
            &format!(
                "Swach {} is the latest version available.",
                app.package_info().version
            ),
        ),
        Err(error) => message(app, "Update failed", &error.to_string()),
    }
}

/// Downloads a newer version and offers to restart into it. Windows quits as
/// soon as its installer starts, so there the install waits for Restart;
/// elsewhere it installs anyway and applies on the next launch.
/// Returns whether there was an update.
async fn install_update(app: &AppHandle, asked: bool) -> tauri_plugin_updater::Result<bool> {
    let Some(update) = app.updater()?.check().await? else {
        return Ok(false);
    };

    let bytes = update.download(|_, _| {}, || {}).await?;

    let _dialog = asked.then(|| crate::menubar::dialog_open(app));
    let restart = app
        .dialog()
        .message("A new version has been downloaded. Restart Swach to apply it.")
        .title(format!("Swach {} is ready", update.version))
        .kind(MessageDialogKind::Info)
        .buttons(MessageDialogButtons::OkCancelCustom(
            "Restart".into(),
            "Later".into(),
        ))
        .blocking_show();

    if restart || cfg!(not(windows)) {
        update.install(bytes)?;
    }
    if restart {
        app.restart();
    }

    Ok(true)
}

fn message(app: &AppHandle, title: &str, text: &str) {
    let _dialog = crate::menubar::dialog_open(app);
    app.dialog()
        .message(text)
        .title(title)
        .kind(MessageDialogKind::Info)
        .blocking_show();
}
