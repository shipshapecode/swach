fn main() {
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "app_version",
            "check_for_updates",
            "copy_to_clipboard",
            "export_data",
            "finish_migration",
            "import_data",
            "launch_picker",
            "notify",
            "open_external",
            "os_theme",
            "pending_migration",
            "picker_input",
            "quit",
            "set_auto_start",
            "set_show_dock_icon",
            "show_dock_icon",
            "take_shared_palettes",
        ]),
    ))
    .expect("failed to run tauri-build");
}
