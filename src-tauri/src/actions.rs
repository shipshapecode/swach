use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;

use crate::events::{emit, NativeEvent, PickerTarget, UndoRedo};
use crate::menubar;
use crate::picker;

/// Everything a menu item or global shortcut can trigger.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    ColorPicker,
    ContrastChecker,
    Documentation,
    Quit,
    Redo,
    Undo,
}

impl Action {
    const ALL: [Action; 6] = [
        Action::ColorPicker,
        Action::ContrastChecker,
        Action::Documentation,
        Action::Quit,
        Action::Redo,
        Action::Undo,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Action::ColorPicker => "color-picker",
            Action::ContrastChecker => "contrast-checker",
            Action::Documentation => "documentation",
            Action::Quit => "quit",
            Action::Redo => "redo",
            Action::Undo => "undo",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Action::ColorPicker => "Color Picker",
            Action::ContrastChecker => "Contrast Checker",
            Action::Documentation => "View Documentation",
            Action::Quit => "Quit",
            Action::Redo => "Redo",
            Action::Undo => "Undo",
        }
    }

    pub fn from_id(id: &str) -> Option<Action> {
        Action::ALL.into_iter().find(|action| action.id() == id)
    }

    pub fn perform(self, app: &AppHandle) {
        match self {
            Action::ColorPicker => picker::launch(app, PickerTarget::Global),
            Action::ContrastChecker => {
                menubar::show(app, crate::tray::anchor(app));
                emit(app, NativeEvent::OpenContrastChecker);
            }
            Action::Documentation => {
                let _ = app
                    .opener()
                    .open_url("https://swach.io/docs/", None::<&str>);
            }
            Action::Quit => app.exit(0),
            Action::Redo => emit(app, NativeEvent::UndoRedo(UndoRedo::Redo)),
            Action::Undo => emit(app, NativeEvent::UndoRedo(UndoRedo::Undo)),
        }
    }
}
