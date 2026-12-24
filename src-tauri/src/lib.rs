use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager, WebviewWindow, WindowEvent,
};

#[cfg(target_os = "windows")]
use window_vibrancy::{apply_acrylic, apply_blur, apply_mica, clear_acrylic, clear_blur, clear_mica};

fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

#[cfg(target_os = "windows")]
fn apply_native_vibrancy(window: &WebviewWindow, dark: bool, r: u8, g: u8, b: u8, alpha: u8) {
    let _ = clear_acrylic(window);
    let _ = clear_blur(window);
    let _ = clear_mica(window);

    // Prefer hardware-accelerated DWM Acrylic (Windows 10/11), then Mica (Win11), then Blur
    if apply_acrylic(window, Some((r, g, b, alpha))).is_err() {
        if apply_mica(window, Some(dark)).is_err() {
            let _ = apply_blur(window, Some((r, g, b, alpha)));
        }
    }
}

#[tauri::command]
fn window_minimize(window: WebviewWindow) {
    let _ = window.minimize();
}

#[tauri::command]
fn window_toggle_maximize(window: WebviewWindow) -> bool {
    let maximized = window.is_maximized().unwrap_or(false);
    if maximized {
        let _ = window.unmaximize();
        false
    } else {
        let _ = window.maximize();
        true
    }
}

#[tauri::command]
fn window_is_maximized(window: WebviewWindow) -> bool {
    window.is_maximized().unwrap_or(false)
}

#[tauri::command]
fn window_hide_to_tray(window: WebviewWindow) {
    let _ = window.hide();
}

#[tauri::command]
fn window_quit(app: AppHandle) {
    app.exit(0);
}

#[tauri::command]
fn window_start_dragging(window: WebviewWindow) {
    let _ = window.start_dragging();
}

#[tauri::command]
fn set_vibrancy_tint(window: WebviewWindow, dark: bool, r: u8, g: u8, b: u8, alpha: u8) {
    #[cfg(target_os = "windows")]
    {
        apply_native_vibrancy(&window, dark, r, g, b, alpha);
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (window, dark, r, g, b, alpha);
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            window_minimize,
            window_toggle_maximize,
            window_is_maximized,
            window_hide_to_tray,
            window_quit,
            window_start_dragging,
            set_vibrancy_tint,
        ])
        .setup(|app| {
            if let Some(window) = app.get_webview_window("main") {
                #[cfg(target_os = "windows")]
                apply_native_vibrancy(&window, true, 18, 20, 24, 110);
            }

            let open_item = MenuItem::with_id(app, "open", "Open Mixer", true, None::<&str>)?;
            let hide_item = MenuItem::with_id(app, "hide", "Minimize to Tray", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open_item, &hide_item, &quit_item])?;

            let mut tray_builder = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("Windows Audio Mixer")
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" => show_main_window(app),
                    "hide" => {
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.hide();
                        }
                    }
                    "quit" => {
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_main_window(tray.app_handle());
                    }
                });

            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }

            tray_builder.build(app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            // Keep audio routing alive by hiding the window to the system tray on close
            if let WindowEvent::CloseRequested { api, .. } = event {
                let _ = window.hide();
                api.prevent_close();
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running Windows Audio Mixer");
}
