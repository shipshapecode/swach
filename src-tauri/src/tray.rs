use tauri::{AppHandle, Manager};

use crate::actions::Action;

const MENU: [Option<Action>; 4] = [
    Some(Action::ColorPicker),
    Some(Action::ContrastChecker),
    None,
    Some(Action::Quit),
];

#[cfg(not(target_os = "linux"))]
pub fn install(app: &AppHandle) -> tauri::Result<()> {
    use tauri::image::Image;
    use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
    use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

    use crate::menubar::{self, Anchor};

    let menu = Menu::new(app)?;
    for entry in MENU {
        match entry {
            Some(action) => menu.append(&MenuItem::with_id(
                app,
                action.id(),
                action.label(),
                true,
                None::<&str>,
            )?)?,
            None => menu.append(&PredefinedMenuItem::separator(app)?)?,
        }
    }

    let builder = TrayIconBuilder::with_id("main");
    #[cfg(target_os = "macos")]
    let builder = builder.icon_templated(Image::from_bytes(include_bytes!(
        "../icons/tray/macos.png"
    ))?);
    #[cfg(target_os = "windows")]
    let builder = builder.icon(Image::from_bytes(include_bytes!(
        "../icons/tray/windows.png"
    ))?);

    builder
        .tooltip("Swach")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                rect,
                ..
            } = event
            {
                let app = tray.app_handle();
                menubar::toggle(app, Anchor::Tray(physical(app, rect)));
            }
        })
        .build(app)?;

    Ok(())
}

/// Where the window opens: under the tray icon when its bounds are known.
#[cfg(not(target_os = "linux"))]
pub fn anchor(app: &AppHandle) -> crate::menubar::Anchor {
    use crate::menubar::Anchor;

    match app
        .tray_by_id("main")
        .and_then(|tray| tray.rect().ok().flatten())
    {
        Some(rect) => Anchor::Tray(physical(app, rect)),
        None => Anchor::Unknown,
    }
}

#[cfg(not(target_os = "linux"))]
fn physical(app: &AppHandle, rect: tauri::Rect) -> tauri::PhysicalRect<f64, f64> {
    let scale = app
        .get_webview_window(crate::menubar::LABEL)
        .and_then(|window| window.scale_factor().ok())
        .unwrap_or(1.0);

    tauri::PhysicalRect {
        position: rect.position.to_physical(scale),
        size: rect.size.to_physical(scale),
    }
}

/// Linux uses StatusNotifierItem directly: Tauri's libappindicator tray never
/// reports left clicks, which is why some desktops needed a right click to open
/// Swach. ksni receives `Activate` from every host that supports the protocol.
#[cfg(target_os = "linux")]
pub fn install(app: &AppHandle) -> tauri::Result<()> {
    use ksni::TrayMethods;

    use crate::menubar;

    let tray = SwachTray {
        app: app.clone(),
        icon: linux_icon()?,
    };
    let app = app.clone();

    tauri::async_runtime::spawn(async move {
        match tray.spawn().await {
            Ok(handle) => {
                app.manage(LinuxTray(handle));
            }
            Err(error) => {
                eprintln!("[swach] no system tray available ({error}), using a normal window");
                menubar::become_standalone(&app);
                menubar::show(&app, menubar::Anchor::Unknown);
            }
        }
    });

    Ok(())
}

#[cfg(target_os = "linux")]
pub fn anchor(_app: &AppHandle) -> crate::menubar::Anchor {
    crate::menubar::Anchor::Unknown
}

#[cfg(target_os = "linux")]
struct LinuxTray(#[allow(dead_code)] ksni::Handle<SwachTray>);

#[cfg(target_os = "linux")]
struct SwachTray {
    app: AppHandle,
    icon: ksni::Icon,
}

#[cfg(target_os = "linux")]
fn linux_icon() -> tauri::Result<ksni::Icon> {
    let image = tauri::image::Image::from_bytes(include_bytes!("../icons/tray/linux.png"))?;
    // StatusNotifierItem pixmaps are ARGB32 in network byte order.
    let data = image
        .rgba()
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|&[r, g, b, a]| [a, r, g, b])
        .collect();

    Ok(ksni::Icon {
        width: image.width() as i32,
        height: image.height() as i32,
        data,
    })
}

#[cfg(target_os = "linux")]
impl ksni::Tray for SwachTray {
    fn id(&self) -> String {
        "swach".into()
    }

    fn title(&self) -> String {
        "Swach".into()
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        vec![self.icon.clone()]
    }

    fn activate(&mut self, x: i32, y: i32) {
        crate::menubar::toggle(
            &self.app,
            crate::menubar::Anchor::Point(tauri::PhysicalPosition::new(x as f64, y as f64)),
        );
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        // Hosts that ignore left clicks still show this menu.
        let open = ksni::menu::StandardItem {
            label: "Open Swach".into(),
            activate: Box::new(|tray: &mut Self| {
                crate::menubar::show(&tray.app, crate::menubar::Anchor::Unknown)
            }),
            ..Default::default()
        };

        [open.into(), ksni::MenuItem::Separator]
            .into_iter()
            .chain(MENU.into_iter().map(|entry| {
                match entry {
                    Some(action) => ksni::menu::StandardItem {
                        label: action.label().into(),
                        activate: Box::new(move |tray: &mut Self| action.perform(&tray.app)),
                        ..Default::default()
                    }
                    .into(),
                    None => ksni::MenuItem::Separator,
                }
            }))
            .collect()
    }
}
