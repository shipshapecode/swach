use std::sync::OnceLock;

use tauri::AppHandle;
use tauri_plugin_hue_hunter::{Color, HueHunterExt};

use crate::events::{emit, PickerTarget};
use crate::{menubar, tray};

pub fn launch(app: &AppHandle, target: PickerTarget) {
    if app.hue_hunter().is_picking() {
        return;
    }
    menubar::hide(app);

    let handle = app.clone();
    app.hue_hunter().pick(move |picked| {
        match picked {
            Ok(Some(color)) => emit(&handle, target.picked(color)),
            Ok(None) => {}
            Err(error) => eprintln!("[swach] color picker failed: {error}"),
        }
        menubar::show(&handle, tray::anchor(&handle));
    });
}

/// The nearest named color by RGB distance, from the same list the app uses.
pub fn color_name(color: Color) -> String {
    static NAMES: OnceLock<Vec<(Color, String)>> = OnceLock::new();

    let names = NAMES.get_or_init(|| {
        let by_hex: std::collections::HashMap<String, String> = serde_json::from_str(include_str!(
            "../../node_modules/color-name-list/dist/colornames.min.json"
        ))
        .unwrap_or_default();

        by_hex
            .into_iter()
            .filter_map(|(hex, name)| {
                let value = u32::from_str_radix(&hex, 16).ok()?;
                let rgb = Color::new((value >> 16) as u8, (value >> 8) as u8, value as u8);
                Some((rgb, name))
            })
            .collect()
    });

    let distance = |other: &Color| {
        let d = |a: u8, b: u8| (a as i32 - b as i32).pow(2);
        d(color.r, other.r) + d(color.g, other.g) + d(color.b, other.b)
    };

    names
        .iter()
        .min_by_key(|(rgb, _)| distance(rgb))
        .map_or_else(|| "Unknown".to_owned(), |(_, name)| name.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_exact_and_nearby_colors() {
        assert_eq!(color_name(Color::new(0, 0, 0)), "Black");
        assert_eq!(color_name(Color::new(255, 255, 255)), "White");
        assert_eq!(color_name(Color::new(1, 1, 1)), "Binary Black");
        assert_eq!(color_name(Color::new(0, 0, 1)), "Black");
    }
}
