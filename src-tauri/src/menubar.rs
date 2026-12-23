use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use tauri::{
    webview::PageLoadEvent, AppHandle, Manager, PhysicalPosition, PhysicalRect, PhysicalSize,
    WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent,
};

use crate::events::{emit, NativeEvent};

pub const LABEL: &str = "main";
const WIDTH: f64 = 362.0;
const HEIGHT: f64 = 703.0;
/// Clicking the tray icon blurs the window before the click arrives. A click
/// this soon after a blur hide is the same gesture, so it must not reopen.
const BLUR_CLICK_WINDOW: Duration = Duration::from_millis(300);

/// Where the user asked for the window to appear, in physical pixels.
#[derive(Clone, Copy, Debug)]
pub enum Anchor {
    /// The tray icon's bounds, when the platform reports them.
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    Tray(PhysicalRect<f64, f64>),
    /// A point inside the tray icon, as StatusNotifierItem hosts report it.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    Point(PhysicalPosition<f64>),
    /// No tray location is known, such as at startup on Linux.
    Unknown,
}

#[derive(Default)]
pub struct MenubarState {
    /// Set when there is no tray to reopen the window from, so it behaves as
    /// an ordinary window instead.
    standalone: AtomicBool,
    blur_hidden_at: Mutex<Option<Instant>>,
    open_dialogs: AtomicUsize,
}

/// Keeps the window open while a native dialog has focus.
pub struct DialogGuard(AppHandle);

impl Drop for DialogGuard {
    fn drop(&mut self) {
        self.0
            .state::<MenubarState>()
            .open_dialogs
            .fetch_sub(1, Ordering::SeqCst);
    }
}

pub fn dialog_open(app: &AppHandle) -> DialogGuard {
    app.state::<MenubarState>()
        .open_dialogs
        .fetch_add(1, Ordering::SeqCst);
    DialogGuard(app.clone())
}

pub fn init_script() -> String {
    let os = match std::env::consts::OS {
        "macos" => "darwin",
        "windows" => "win32",
        other => other,
    };
    format!("window.__SWACH_NATIVE__ = Object.freeze({{ os: {os:?} }});")
}

/// Creates the hidden popover, on the welcome screen when `welcome`.
/// `show_on_load` opens it once the page loads.
pub fn create(app: &AppHandle, welcome: bool, show_on_load: bool) -> tauri::Result<WebviewWindow> {
    let page = if welcome {
        "index.html#/welcome"
    } else {
        "index.html"
    };

    let window = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App(page.into()))
        .title("Swach")
        .inner_size(WIDTH, HEIGHT)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .decorations(false)
        .skip_taskbar(true)
        .visible(false)
        .initialization_script(init_script())
        // Tauri's file-drop handler claims every drag over the window, so
        // the page never sees the HTML5 drag events that sort palettes.
        .disable_drag_drop_handler()
        .on_page_load(move |window, payload| {
            if show_on_load && payload.event() == PageLoadEvent::Finished {
                let app = window.app_handle();
                show(app, crate::tray::anchor(app));
            }
        })
        .build()?;

    let handle = app.clone();
    window.on_window_event(move |event| match event {
        // With no tray, closing the only window has to quit or Swach is unreachable.
        WindowEvent::CloseRequested { api, .. } => {
            if handle
                .state::<MenubarState>()
                .standalone
                .load(Ordering::SeqCst)
            {
                handle.exit(0);
            } else {
                api.prevent_close();
                hide(&handle);
            }
        }
        WindowEvent::Focused(false) => {
            let state = handle.state::<MenubarState>();
            if !state.standalone.load(Ordering::SeqCst)
                && state.open_dialogs.load(Ordering::SeqCst) == 0
            {
                *state.blur_hidden_at.lock().unwrap() = Some(Instant::now());
                if let Some(window) = handle.get_webview_window(LABEL) {
                    let _ = window.hide();
                }
            }
        }
        WindowEvent::ThemeChanged(theme) => {
            emit(handle.app_handle(), NativeEvent::SetTheme((*theme).into()));
        }
        _ => {}
    });

    Ok(window)
}

/// Turns the menubar popover into a normal window, for desktops with no tray.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn become_standalone(app: &AppHandle) {
    app.state::<MenubarState>()
        .standalone
        .store(true, Ordering::SeqCst);

    if let Some(window) = app.get_webview_window(LABEL) {
        let _ = window.set_decorations(true);
        let _ = window.set_skip_taskbar(false);
        if let Some(monitor) = app.primary_monitor().ok().flatten() {
            let area = *monitor.work_area();
            let size = physical_size(&monitor);
            let centered = PhysicalPosition::new(
                area.position.x + (area.size.width.saturating_sub(size.width) / 2) as i32,
                area.position.y + (area.size.height.saturating_sub(size.height) / 2) as i32,
            );
            let _ = window.set_position(centered);
        }
    }
}

pub fn toggle(app: &AppHandle, anchor: Anchor) {
    let Some(window) = app.get_webview_window(LABEL) else {
        return;
    };

    let just_blurred = app
        .state::<MenubarState>()
        .blur_hidden_at
        .lock()
        .unwrap()
        .take()
        .is_some_and(|at| at.elapsed() < BLUR_CLICK_WINDOW);

    if just_blurred {
        return;
    }

    if window.is_visible().unwrap_or(false) {
        let _ = window.hide();
    } else {
        show(app, anchor);
    }
}

pub fn show(app: &AppHandle, anchor: Anchor) {
    let Some(window) = app.get_webview_window(LABEL) else {
        return;
    };

    if !app
        .state::<MenubarState>()
        .standalone
        .load(Ordering::SeqCst)
    {
        if let Some(position) = placement(app, anchor) {
            let _ = window.set_position(position);
        }
    }

    let _ = window.show();
    let _ = window.unminimize();
    let _ = window.set_focus();
}

pub fn hide(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(LABEL) {
        let _ = window.hide();
    }
}

fn placement(app: &AppHandle, anchor: Anchor) -> Option<PhysicalPosition<i32>> {
    let point = |position| PhysicalRect {
        position,
        size: PhysicalSize::new(0.0, 0.0),
    };
    let anchor = match anchor {
        // Right after launch macOS reports an empty frame for the status item.
        Anchor::Tray(rect) if rect.size.width > 0.0 && rect.size.height > 0.0 => Some(rect),
        Anchor::Tray(_) => None,
        Anchor::Point(at) if at.x != 0.0 || at.y != 0.0 => Some(point(at)),
        // Some StatusNotifierItem hosts report (0, 0); the cursor is on the icon.
        Anchor::Point(_) => Some(point(app.cursor_position().ok()?)),
        Anchor::Unknown => None,
    };

    let probe = match anchor {
        Some(rect) => rect.position,
        None => app.cursor_position().ok()?,
    };
    let monitor = app
        .monitor_from_point(probe.x, probe.y)
        .ok()
        .flatten()
        .or_else(|| app.primary_monitor().ok().flatten())?;

    Some(place(anchor, *monitor.work_area(), physical_size(&monitor)))
}

/// The popover's size on `monitor`. Linux reports a zero size for a window
/// that has never been shown, so it comes from the fixed logical size.
fn physical_size(monitor: &tauri::Monitor) -> PhysicalSize<u32> {
    let scale = monitor.scale_factor();
    PhysicalSize::new(
        (WIDTH * scale).round() as u32,
        (HEIGHT * scale).round() as u32,
    )
}

/// Centers a window of `size` on the anchor, below it when the anchor is in
/// the top half of the work area (macOS, most Linux panels) and above it
/// otherwise (the Windows taskbar), kept inside the work area. With no anchor
/// it goes in the top right corner.
fn place(
    anchor: Option<PhysicalRect<f64, f64>>,
    area: PhysicalRect<i32, u32>,
    size: PhysicalSize<u32>,
) -> PhysicalPosition<i32> {
    let (width, height) = (size.width as f64, size.height as f64);
    let (left, top) = (area.position.x as f64, area.position.y as f64);
    let (right, bottom) = (left + area.size.width as f64, top + area.size.height as f64);

    let (x, y) = match anchor {
        None => (right - width, top),
        Some(anchor) => {
            let center_x = anchor.position.x + anchor.size.width / 2.0;
            let below = anchor.position.y < top + (bottom - top) / 2.0;
            let y = if below {
                anchor.position.y + anchor.size.height
            } else {
                anchor.position.y - height
            };
            (center_x - width / 2.0, y)
        }
    };

    PhysicalPosition::new(
        x.clamp(left, (right - width).max(left)).round() as i32,
        y.clamp(top, (bottom - height).max(top)).round() as i32,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: PhysicalSize<u32> = PhysicalSize::new(724, 1406);

    fn area(x: i32, y: i32, width: u32, height: u32) -> PhysicalRect<i32, u32> {
        PhysicalRect {
            position: PhysicalPosition::new(x, y),
            size: PhysicalSize::new(width, height),
        }
    }

    fn tray(x: f64, y: f64, width: f64, height: f64) -> Option<PhysicalRect<f64, f64>> {
        Some(PhysicalRect {
            position: PhysicalPosition::new(x, y),
            size: PhysicalSize::new(width, height),
        })
    }

    #[test]
    fn opens_below_a_menu_bar_icon_centered_on_it() {
        let screen = area(0, 66, 3456, 1988);
        let position = place(tray(2000.0, 0.0, 76.0, 66.0), screen, WINDOW);
        assert_eq!(position, PhysicalPosition::new(2000 + 38 - 362, 66));
    }

    #[test]
    fn stays_on_screen_for_an_icon_at_the_right_edge() {
        let screen = area(0, 66, 3456, 1988);
        let position = place(tray(3420.0, 0.0, 36.0, 66.0), screen, WINDOW);
        assert_eq!(position, PhysicalPosition::new(3456 - 724, 66));
    }

    #[test]
    fn opens_above_a_bottom_taskbar_icon() {
        let screen = area(0, 0, 1920, 1040);
        let position = place(
            tray(1700.0, 1040.0, 40.0, 40.0),
            screen,
            PhysicalSize::new(362, 703),
        );
        assert_eq!(position, PhysicalPosition::new(1720 - 181, 1040 - 703));
    }

    #[test]
    fn uses_the_top_right_corner_without_an_anchor() {
        let screen = area(1920, 30, 2560, 1410);
        let position = place(None, screen, WINDOW);
        assert_eq!(position, PhysicalPosition::new(1920 + 2560 - 724, 30));
    }

    #[test]
    fn treats_a_point_like_a_zero_sized_icon() {
        let screen = area(0, 27, 1920, 1053);
        let position = place(
            tray(960.0, 13.0, 0.0, 0.0),
            screen,
            PhysicalSize::new(362, 703),
        );
        assert_eq!(position, PhysicalPosition::new(960 - 181, 27));
    }
}
