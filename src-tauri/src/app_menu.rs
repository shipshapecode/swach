use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Wry};

use crate::actions::Action;

/// The macOS menu bar menu. It also gives the webview its Edit shortcuts
/// (copy, paste, select all), which WKWebView only gets through the menu.
pub fn build(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let item = |action: Action, accelerator: Option<&str>| {
        MenuItem::with_id(app, action.id(), action.label(), true, accelerator)
    };

    Menu::with_items(
        app,
        &[
            &Submenu::with_items(
                app,
                "Swach",
                true,
                &[
                    &PredefinedMenuItem::about(app, Some("About Swach"), None)?,
                    &PredefinedMenuItem::separator(app)?,
                    &PredefinedMenuItem::quit(app, Some("Quit Swach"))?,
                ],
            )?,
            &Submenu::with_items(
                app,
                "File",
                true,
                &[
                    &item(Action::ColorPicker, None)?,
                    &item(Action::ContrastChecker, None)?,
                    &PredefinedMenuItem::separator(app)?,
                    &PredefinedMenuItem::close_window(app, None)?,
                ],
            )?,
            &Submenu::with_items(
                app,
                "Edit",
                true,
                &[
                    &item(Action::Undo, Some("CmdOrCtrl+Z"))?,
                    &item(Action::Redo, Some("Shift+CmdOrCtrl+Z"))?,
                    &PredefinedMenuItem::separator(app)?,
                    &PredefinedMenuItem::cut(app, None)?,
                    &PredefinedMenuItem::copy(app, None)?,
                    &PredefinedMenuItem::paste(app, None)?,
                    &PredefinedMenuItem::select_all(app, None)?,
                ],
            )?,
            &Submenu::with_items(app, "Help", true, &[&item(Action::Documentation, None)?])?,
        ],
    )
}
