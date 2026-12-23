#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actions;
#[cfg(target_os = "macos")]
mod app_menu;
mod commands;
mod events;
mod menubar;
mod picker;
mod settings;
mod tray;
mod updater;

use tauri::{AppHandle, Manager, Url};
use tauri_plugin_deep_link::DeepLinkExt;
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

use crate::actions::Action;
use crate::events::SharedPaletteLinks;
use crate::settings::Setting;

const SHORTCUTS: [(Code, Action); 2] = [
    (Code::KeyP, Action::ColorPicker),
    (Code::KeyC, Action::ContrastChecker),
];

fn main() {
    #[cfg(feature = "test-harness")]
    if let Some(url) = std::env::args().skip(1).find(|arg| arg.starts_with("http")) {
        return run_test_harness(url);
    }

    run_app();
}

/// Plugins, state, and commands that the app and the test harness share.
fn builder() -> tauri::Builder<tauri::Wry> {
    tauri::Builder::default()
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--hidden"]),
        ))
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_store::Builder::new().build())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(
            tauri_plugin_hue_hunter::Builder::new()
                .color_name(picker::color_name)
                .build(),
        )
        .manage(menubar::MenubarState::default())
        .manage(SharedPaletteLinks::default())
        .invoke_handler(tauri::generate_handler![
            commands::app_version,
            commands::check_for_updates,
            commands::copy_to_clipboard,
            commands::export_data,
            commands::import_data,
            commands::launch_picker,
            commands::notify,
            commands::open_external,
            commands::os_theme,
            commands::quit,
            commands::set_auto_start,
            commands::set_show_dock_icon,
            commands::show_dock_icon,
            commands::take_shared_palettes,
        ])
}

fn run_app() {
    let hidden = std::env::args().any(|arg| arg == "--hidden");

    builder()
        // Must come first so a second launch exits before anything else starts.
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            menubar::show(app, tray::anchor(app));
        }))
        .plugin(tauri_plugin_deep_link::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    // On X11 this runs on global-hotkey's thread, and
                    // registering a shortcut from it (the color picker's
                    // Escape) deadlocks against the main thread.
                    if event.state() == ShortcutState::Pressed {
                        let (app, shortcut) = (app.clone(), *shortcut);
                        std::thread::spawn(move || on_shortcut(&app, &shortcut));
                    }
                })
                .build(),
        )
        .on_menu_event(|app, event| {
            if let Some(action) = Action::from_id(event.id().as_ref()) {
                action.perform(app);
            }
        })
        .setup(move |app| {
            let app = app.handle();
            apply_dock_icon(app, Setting::ShowDockIcon.get(app));
            #[cfg(target_os = "macos")]
            app.set_menu(app_menu::build(app)?)?;

            let welcome = Setting::FirstRun.get(app);
            if welcome {
                let _ = Setting::FirstRun.set(app, false);
            }
            menubar::create(app, welcome, !hidden)?;
            tray::install(app)?;
            updater::start(app);

            let modifiers = Modifiers::CONTROL | Modifiers::SUPER | Modifiers::ALT;
            for (code, _) in SHORTCUTS {
                if let Err(error) = app
                    .global_shortcut()
                    .register(Shortcut::new(Some(modifiers), code))
                {
                    eprintln!("[swach] could not register a global shortcut: {error}");
                }
            }

            #[cfg(any(windows, target_os = "linux"))]
            let _ = app.deep_link().register_all();
            let links = app.clone();
            app.deep_link().on_open_url(move |event| {
                for url in event.urls() {
                    open_link(&links, &url);
                }
            });
            if let Ok(Some(urls)) = app.deep_link().get_current() {
                for url in urls {
                    open_link(app, &url);
                }
            }

            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building Swach")
        .run(|app, event| {
            // A Dock click, or opening Swach again from Finder, reopens it.
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = event {
                menubar::show(app, tray::anchor(app));
            }
            #[cfg(not(target_os = "macos"))]
            let _ = (app, event);
        });
}

fn on_shortcut(app: &AppHandle, shortcut: &Shortcut) {
    let modifiers = Modifiers::CONTROL | Modifiers::SUPER | Modifiers::ALT;
    if let Some((_, action)) = SHORTCUTS
        .into_iter()
        .find(|(code, _)| shortcut.matches(modifiers, *code))
    {
        action.perform(app);
    }
}

/// `swach://palette?data=<encoded JSON>` links, from the website's share button.
fn open_link(app: &AppHandle, url: &Url) {
    menubar::show(app, tray::anchor(app));

    if let Some((_, query)) = url.as_str().split_once("?data=") {
        app.state::<SharedPaletteLinks>()
            .open(app, query.to_string());
    }
}

pub fn apply_dock_icon(app: &AppHandle, show: bool) {
    #[cfg(target_os = "macos")]
    {
        let policy = if show {
            tauri::ActivationPolicy::Regular
        } else {
            tauri::ActivationPolicy::Accessory
        };
        let _ = app.set_activation_policy(policy);
        #[cfg(debug_assertions)]
        if show {
            let _ = app.run_on_main_thread(set_dev_dock_icon);
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (app, show);
}

/// `tauri dev` runs a bare binary with no bundle icon, so joining the Dock
/// shows the generic executable icon. Give it Swach's icon instead.
#[cfg(all(target_os = "macos", debug_assertions))]
fn set_dev_dock_icon() {
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};

    const ICON: &[u8] = include_bytes!("../icons/icon.icns");
    unsafe {
        let data: *mut AnyObject = msg_send![class!(NSData), dataWithBytes: ICON.as_ptr().cast::<std::ffi::c_void>(), length: ICON.len()];
        let image: *mut AnyObject = msg_send![class!(NSImage), alloc];
        let image: *mut AnyObject = msg_send![image, initWithData: data];
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let _: () = msg_send![app, setApplicationIconImage: image];
    }
}

/// Opens testem's page in a window with IPC access, so the suite runs against
/// the real commands in the real webview.
#[cfg(feature = "test-harness")]
fn run_test_harness(url: String) {
    builder()
        .setup(move |app| {
            settings::reset(app.handle())?;
            let url = url
                .parse()
                .map_err(|e| format!("bad test URL {url}: {e}"))?;
            tauri::WebviewWindowBuilder::new(app, "tests", tauri::WebviewUrl::External(url))
                .title("Swach tests")
                .inner_size(1440.0, 900.0)
                // WebKit throttles a covered window's timers, which times
                // tests out when other windows sit on top of it.
                .always_on_top(true)
                .initialization_script(menubar::init_script())
                .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running the Swach test harness");
}
