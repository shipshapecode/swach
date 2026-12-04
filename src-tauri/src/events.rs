use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

/// Events the Ember app subscribes to through its platform service.
pub enum NativeEvent {
    ChangeColor(String),
    OpenContrastChecker,
    OpenSharedPalette(String),
    PickContrastBgColor(String),
    PickContrastFgColor(String),
    SetTheme(OsTheme),
    UndoRedo(UndoRedo),
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum OsTheme {
    Light,
    Dark,
}

impl From<tauri::Theme> for OsTheme {
    fn from(theme: tauri::Theme) -> Self {
        match theme {
            tauri::Theme::Dark => OsTheme::Dark,
            _ => OsTheme::Light,
        }
    }
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum UndoRedo {
    Undo,
    Redo,
}

#[derive(Clone, Copy, Deserialize, PartialEq, Eq, Debug)]
#[serde(rename_all = "camelCase")]
pub enum PickerTarget {
    Global,
    ContrastBg,
    ContrastFg,
}

impl PickerTarget {
    pub fn picked(self, color: String) -> NativeEvent {
        match self {
            PickerTarget::Global => NativeEvent::ChangeColor(color),
            PickerTarget::ContrastBg => NativeEvent::PickContrastBgColor(color),
            PickerTarget::ContrastFg => NativeEvent::PickContrastFgColor(color),
        }
    }
}

/// Holds share links until the page can listen for `openSharedPalette`.
/// Tauri does not queue events, and a link that launches Swach arrives before
/// the Ember app has subscribed.
#[derive(Default)]
pub struct SharedPaletteLinks(Mutex<Links>);

#[derive(Default)]
struct Links {
    listening: bool,
    pending: Vec<String>,
}

impl SharedPaletteLinks {
    pub fn open(&self, app: &AppHandle, query: String) {
        let mut links = self.0.lock().unwrap();
        if links.listening {
            drop(links);
            emit(app, NativeEvent::OpenSharedPalette(query));
        } else {
            links.pending.push(query);
        }
    }

    /// The page is listening from now on. Returns the links it missed.
    pub fn take(&self) -> Vec<String> {
        let mut links = self.0.lock().unwrap();
        links.listening = true;
        std::mem::take(&mut links.pending)
    }
}

pub fn emit(app: &AppHandle, event: NativeEvent) {
    let result = match event {
        NativeEvent::ChangeColor(color) => app.emit("changeColor", color),
        NativeEvent::OpenContrastChecker => app.emit("openContrastChecker", ()),
        NativeEvent::OpenSharedPalette(query) => app.emit("openSharedPalette", query),
        NativeEvent::PickContrastBgColor(color) => app.emit("pickContrastBgColor", color),
        NativeEvent::PickContrastFgColor(color) => app.emit("pickContrastFgColor", color),
        NativeEvent::SetTheme(theme) => app.emit("setTheme", theme),
        NativeEvent::UndoRedo(kind) => app.emit("undoRedo", kind),
    };

    if let Err(error) = result {
        eprintln!("[swach] failed to emit event: {error}");
    }
}
