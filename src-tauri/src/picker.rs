use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use hue_hunter_sampler::sampler::create_sampler;
use hue_hunter_sampler::types::{Color, Point};
use serde::{Deserialize, Serialize};
use tauri::{
    AppHandle, LogicalPosition, LogicalSize, Manager, PhysicalPosition, WebviewUrl,
    WebviewWindowBuilder,
};
use tauri_plugin_global_shortcut::GlobalShortcutExt;

use crate::events::{emit, PickerTarget};
use crate::menubar;

pub const LABEL: &str = "magnifier";
pub const ESCAPE: &str = "Escape";
const FRAME: Duration = Duration::from_micros(1_000_000 / 15);
const DIAMETERS: [u32; 11] = [120, 150, 180, 210, 240, 270, 300, 330, 360, 390, 420];
const SQUARE_SIZES: std::ops::RangeInclusive<u32> = 10..=40;
const SQUARE_STEP: i32 = 2;

/// Input from the magnifier page, which is hue-hunter's prebuilt renderer.
#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub enum PickerInput {
    Select,
    Cancel,
    ZoomDiameter(i32),
    ZoomDensity(i32),
}

#[derive(Default)]
pub struct PickerState(Mutex<Slot>);

#[derive(Default)]
enum Slot {
    #[default]
    Idle,
    Active(Session),
    /// The session is cleaning up its shortcut and window. A new one waits,
    /// or that cleanup would remove the new session's.
    Ending,
}

struct Session {
    target: PickerTarget,
    stop: Arc<AtomicBool>,
    lens: Arc<Mutex<Lens>>,
    picked: Arc<Mutex<Option<String>>>,
}

#[derive(Clone, Copy)]
struct Lens {
    diameter: u32,
    square_size: u32,
}

impl Lens {
    /// Squares across the circle, odd so there is a center pixel.
    fn grid_size(self) -> usize {
        let fit = (self.diameter as f64 / self.square_size as f64).round() as usize;
        fit | 1
    }

    /// The sampled grid keeps two extra squares per side, so a zoom has
    /// pixels to show before the sampler catches up.
    fn sampled_grid_size(self) -> usize {
        self.grid_size() + 4
    }

    fn zoom_diameter(&mut self, delta: i32) {
        let next = if delta > 0 {
            DIAMETERS.iter().find(|&&d| d > self.diameter)
        } else if delta < 0 {
            DIAMETERS.iter().rev().find(|&&d| d < self.diameter)
        } else {
            None
        };
        self.diameter = next.copied().unwrap_or(self.diameter);
    }

    fn zoom_density(&mut self, delta: i32) {
        let size = self.square_size as i32 + delta * SQUARE_STEP;
        self.square_size = (size.max(0) as u32).clamp(*SQUARE_SIZES.start(), *SQUARE_SIZES.end());
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MagnifierPosition {
    x: f64,
    y: f64,
    display_x: f64,
    display_y: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PixelGrid<'a> {
    center_color: Color,
    color_name: &'a str,
    pixels: &'a [Vec<Color>],
    diameter: u32,
    grid_size: usize,
    square_size: u32,
}

pub fn launch(app: &AppHandle, target: PickerTarget) {
    let state = app.state::<PickerState>();
    let mut slot = state.0.lock().unwrap();
    if !matches!(*slot, Slot::Idle) {
        return;
    }

    let stop = Arc::new(AtomicBool::new(false));
    let lens = Arc::new(Mutex::new(Lens {
        diameter: 180,
        square_size: 20,
    }));
    let picked = Arc::new(Mutex::new(None));
    *slot = Slot::Active(Session {
        target,
        stop: stop.clone(),
        lens: lens.clone(),
        picked: picked.clone(),
    });
    drop(slot);

    menubar::hide(app);
    let _ = app.global_shortcut().register(ESCAPE);

    let app = app.clone();
    std::thread::spawn(move || sample(&app, stop, &lens, &picked));
}

pub fn handle_input(app: &AppHandle, input: PickerInput) {
    let state = app.state::<PickerState>();
    let lens = match &*state.0.lock().unwrap() {
        Slot::Active(session) => session.lens.clone(),
        _ => return,
    };

    match input {
        PickerInput::Select => finish(app, true),
        PickerInput::Cancel => finish(app, false),
        PickerInput::ZoomDiameter(delta) => lens.lock().unwrap().zoom_diameter(delta),
        PickerInput::ZoomDensity(delta) => lens.lock().unwrap().zoom_density(delta),
    }
}

/// Ends the session, sending the color under the cursor when `selected`.
pub fn finish(app: &AppHandle, selected: bool) {
    end(app, selected, |_| true);
}

/// Cancels the session only if it is still the one `stop` belongs to. A
/// sampler thread can outlive its session, and must not end the next one.
fn abandon(app: &AppHandle, stop: &Arc<AtomicBool>) {
    end(app, false, |session| Arc::ptr_eq(&session.stop, stop));
}

fn end(app: &AppHandle, selected: bool, owns: impl FnOnce(&Session) -> bool) {
    let state = app.state::<PickerState>();
    let session = {
        let mut slot = state.0.lock().unwrap();
        match std::mem::replace(&mut *slot, Slot::Ending) {
            Slot::Active(session) if owns(&session) => session,
            other => {
                *slot = other;
                return;
            }
        }
    };

    session.stop.store(true, Ordering::SeqCst);
    let _ = app.global_shortcut().unregister(ESCAPE);

    if let Some(window) = app.get_webview_window(LABEL) {
        let _ = window.destroy();
    }
    *state.0.lock().unwrap() = Slot::Idle;

    if selected {
        if let Some(color) = session.picked.lock().unwrap().take() {
            emit(app, session.target.picked(color));
        }
    }

    menubar::show(app, crate::tray::anchor(app));
}

fn sample(
    app: &AppHandle,
    stop: Arc<AtomicBool>,
    lens: &Mutex<Lens>,
    picked: &Mutex<Option<String>>,
) {
    let mut sampler = match create_sampler() {
        Ok(sampler) => sampler,
        Err(error) => {
            eprintln!("[swach] color picker unavailable: {error}");
            abandon(app, &stop);
            return;
        }
    };

    let mut cursor = Point { x: 0, y: 0 };
    let mut magnifier_open = false;

    while !stop.load(Ordering::SeqCst) {
        let started = Instant::now();
        let current = *lens.lock().unwrap();

        if let Ok(position) = sampler.get_cursor_position() {
            cursor = position;
        }

        match sampler.sample_grid(cursor.x, cursor.y, current.sampled_grid_size()) {
            Ok(grid) => {
                let half = grid.len() / 2;
                let center = grid[half][half];
                *picked.lock().unwrap() = Some(center.hex_string());

                // The first capture triggers the OS screen recording prompt, so the
                // full-screen magnifier only opens once sampling works.
                if !magnifier_open {
                    if stop.load(Ordering::SeqCst) {
                        return;
                    }
                    if let Err(error) = open_magnifier(app) {
                        eprintln!("[swach] could not open the magnifier: {error}");
                        abandon(app, &stop);
                        return;
                    }
                    // `end` sets `stop` before it looks for the window, so if
                    // the session ended while the window opened, one of the two
                    // sides sees the other and the window is closed.
                    if stop.load(Ordering::SeqCst) {
                        if let Some(window) = app.get_webview_window(LABEL) {
                            let _ = window.destroy();
                        }
                        return;
                    }
                    magnifier_open = true;
                }

                render(app, cursor, current, center, &grid);
            }
            Err(error) => {
                eprintln!("[swach] color picker failed to sample: {error}");
                if !magnifier_open {
                    abandon(app, &stop);
                    return;
                }
            }
        }

        if let Some(remaining) = FRAME.checked_sub(started.elapsed()) {
            std::thread::sleep(remaining);
        }
    }
}

fn open_magnifier(app: &AppHandle) -> tauri::Result<()> {
    let cursor = app.cursor_position()?;
    let monitor = app
        .monitor_from_point(cursor.x, cursor.y)?
        .or(app.primary_monitor()?)
        .ok_or(tauri::Error::WindowNotFound)?;
    let scale = monitor.scale_factor();
    let position: LogicalPosition<f64> = monitor.position().to_logical(scale);
    let size: LogicalSize<f64> = monitor.size().to_logical(scale);

    let window =
        WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("magnifier/index.html".into()))
            .title("Swach Color Picker")
            .position(position.x, position.y)
            .inner_size(size.width, size.height)
            .decorations(false)
            .transparent(true)
            .shadow(false)
            .resizable(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .content_protected(true)
            .visible_on_all_workspaces(true)
            .focused(true)
            .initialization_script(include_str!("magnifier.js"))
            .build()?;
    #[cfg(target_os = "macos")]
    cover_menu_bar(&window);

    let handle = app.clone();
    window.on_window_event(move |event| {
        if let tauri::WindowEvent::CloseRequested { .. } = event {
            finish(&handle, false);
        }
    });

    Ok(())
}

/// The cursor in the page's logical pixels, measured from the window's
/// top-left corner in physical pixels first. Absolute logical coordinates
/// don't line up across monitors with different scales on Windows or X11.
fn page_cursor(cursor: (f64, f64), origin: PhysicalPosition<i32>, scale: f64) -> (f64, f64) {
    (
        (cursor.0 - f64::from(origin.x)) / scale,
        (cursor.1 - f64::from(origin.y)) / scale,
    )
}

/// The cursor in physical desktop pixels. X11 samplers already report them.
/// macOS reports points, which the window's scale converts. The Windows
/// sampler divides by the system DPI scale, which is wrong on a monitor with
/// another scale, so the window asks the OS instead.
fn physical_cursor(window: &tauri::WebviewWindow, cursor: Point, scale: f64) -> (f64, f64) {
    let sampled = (f64::from(cursor.x), f64::from(cursor.y));
    if cfg!(target_os = "macos") {
        (sampled.0 * scale, sampled.1 * scale)
    } else if cfg!(windows) {
        window
            .cursor_position()
            .map(|p| (p.x, p.y))
            .unwrap_or(sampled)
    } else {
        let _ = window;
        sampled
    }
}

/// Raises the magnifier over the menu bar and the Dock, which `always_on_top`
/// stays under, so every pixel on screen can be picked.
#[cfg(target_os = "macos")]
fn cover_menu_bar(window: &tauri::WebviewWindow) {
    /// NSScreenSaverWindowLevel, as hue-hunter's Electron picker used.
    const SCREEN_SAVER_LEVEL: isize = 1000;

    let target = window.clone();
    let _ = window.run_on_main_thread(move || {
        if let Ok(ns_window) = target.ns_window() {
            let ns_window = ns_window.cast::<objc2::runtime::AnyObject>();
            // SAFETY: ns_window is this window's live NSWindow, on the main thread.
            unsafe {
                let _: () = objc2::msg_send![ns_window, setLevel: SCREEN_SAVER_LEVEL];
            }
        }
    });
}

fn render(app: &AppHandle, cursor: Point, lens: Lens, center: Color, grid: &[Vec<Color>]) {
    let Some(window) = app.get_webview_window(LABEL) else {
        return;
    };
    let scale = window.scale_factor().unwrap_or(1.0);
    let origin = window.outer_position().unwrap_or_default();

    let (x, y) = page_cursor(physical_cursor(&window, cursor, scale), origin, scale);
    let position = MagnifierPosition {
        x,
        y,
        display_x: 0.0,
        display_y: 0.0,
    };
    let pixels = PixelGrid {
        center_color: center,
        color_name: color_name(center),
        pixels: grid,
        diameter: lens.diameter,
        grid_size: lens.grid_size(),
        square_size: lens.square_size,
    };

    if let (Ok(position), Ok(pixels)) = (
        serde_json::to_string(&position),
        serde_json::to_string(&pixels),
    ) {
        let _ = window.eval(format!("window.__hueHunter?.frame({position}, {pixels})"));
    }
}

/// The nearest named color by RGB distance, from the same list the app uses.
fn color_name(color: Color) -> &'static str {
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
        .map_or("Unknown", |(_, name)| name.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lens(diameter: u32, square_size: u32) -> Lens {
        Lens {
            diameter,
            square_size,
        }
    }

    #[test]
    fn grid_matches_hue_hunter_calculate_grid_size() {
        // calculateGridSize rounds diameter / squareSize, then bumps even counts.
        assert_eq!(lens(180, 20).grid_size(), 9);
        assert_eq!(lens(180, 10).grid_size(), 19);
        assert_eq!(lens(120, 40).grid_size(), 3);
        assert_eq!(lens(150, 20).grid_size(), 9);
        assert_eq!(lens(420, 10).grid_size(), 43);
    }

    #[test]
    fn sampled_grid_adds_two_squares_per_side() {
        assert_eq!(lens(180, 20).sampled_grid_size(), 13);
    }

    #[test]
    fn diameter_steps_through_the_listed_sizes_and_stops_at_the_ends() {
        let mut current = lens(180, 20);
        current.zoom_diameter(1);
        assert_eq!(current.diameter, 210);
        current.zoom_diameter(-1);
        current.zoom_diameter(-1);
        assert_eq!(current.diameter, 150);

        let mut largest = lens(420, 20);
        largest.zoom_diameter(1);
        assert_eq!(largest.diameter, 420);

        let mut smallest = lens(120, 20);
        smallest.zoom_diameter(-1);
        assert_eq!(smallest.diameter, 120);
    }

    #[test]
    fn density_moves_two_pixels_per_step_within_bounds() {
        let mut current = lens(180, 20);
        current.zoom_density(1);
        assert_eq!(current.square_size, 22);
        current.zoom_density(-20);
        assert_eq!(current.square_size, 10);
        current.zoom_density(50);
        assert_eq!(current.square_size, 40);
    }

    #[test]
    fn names_exact_and_nearby_colors() {
        assert_eq!(color_name(Color::new(0, 0, 0)), "Black");
        assert_eq!(color_name(Color::new(255, 255, 255)), "White");
        assert_eq!(color_name(Color::new(1, 1, 1)), "Binary Black");
        assert_eq!(color_name(Color::new(0, 0, 1)), "Black");
    }

    #[test]
    fn parses_picker_input_from_the_magnifier_page() {
        let parse = |json| serde_json::from_str::<PickerInput>(json).unwrap();
        assert!(matches!(parse(r#""select""#), PickerInput::Select));
        assert!(matches!(parse(r#""cancel""#), PickerInput::Cancel));
        assert!(matches!(
            parse(r#"{"zoomDiameter":-1}"#),
            PickerInput::ZoomDiameter(-1)
        ));
        assert!(matches!(
            parse(r#"{"zoomDensity":2}"#),
            PickerInput::ZoomDensity(2)
        ));
    }

    #[test]
    fn page_cursor_is_logical_within_the_window() {
        // A 200% monitor to the right of a 1920px-wide 100% one.
        let origin = PhysicalPosition::new(1920, 0);
        assert_eq!(page_cursor((2000.0, 600.0), origin, 2.0), (40.0, 300.0));
        assert_eq!(
            page_cursor((100.0, 50.0), PhysicalPosition::new(0, 0), 1.0),
            (100.0, 50.0)
        );
    }
}
