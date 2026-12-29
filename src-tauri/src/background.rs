//! Working on with the window closed: an icon by the clock, starting with the computer, and
//! messages from the system.

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_notification::NotificationExt;

use crate::Scheduled;
use crate::error::{Error, Result};

/// How the computer starts the app: without opening the window.
pub const HIDDEN: &str = "--hidden";
const TRAY: &str = "main";

pub fn show_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

pub fn set(app: &AppHandle, on: bool) -> Result<()> {
    // A build for development needs its own server, so the computer cannot start it alone.
    if !cfg!(debug_assertions) {
        let start = app.autolaunch();
        if on {
            start
                .enable()
                .map_err(|e| Error::msg(format!("The app could not be set to start with the computer: {e}")))?;
        } else if start.is_enabled().unwrap_or(false) {
            start.disable().map_err(Error::other)?;
        }
    }
    if on {
        show_tray(app);
    } else if let Some(tray) = app.tray_by_id(TRAY) {
        // Only hidden: on Linux a removed icon keeps its address, and the next one cannot have it.
        tray.set_visible(false).map_err(Error::other)?;
    }
    Ok(())
}

/// Some Linux desktops have no place for such an icon. The app works on without it, and opening
/// the app again brings the window back.
pub fn show_tray(app: &AppHandle) {
    if let Some(tray) = app.tray_by_id(TRAY) {
        if let Err(e) = tray.set_visible(true) {
            log::warn!("no icon by the clock: {e}");
        }
        return;
    }
    // On Linux, a missing system library makes it panic.
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| build_tray(app))) {
        Ok(Ok(())) => {}
        Ok(Err(e)) => log::warn!("no icon by the clock: {e}"),
        Err(_) => log::warn!("no icon by the clock"),
    }
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open Kobo Excel Builder", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let mut tray = TrayIconBuilder::with_id(TRAY)
        .tooltip("Kobo Excel Builder")
        .menu(&Menu::with_items(app, &[&open, &quit])?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show_window(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                show_window(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

/// A message from the system, for when nobody is looking at the window: the page shows its own.
pub fn tell(app: &AppHandle, done: &Scheduled) {
    if app.get_webview_window("main").is_some_and(|w| w.is_focused().unwrap_or(false)) {
        return;
    }
    let (title, body) = message(done);
    if let Err(e) = app.notification().builder().title(title).body(body).show() {
        log::warn!("no message from the system: {e}");
    }
}

fn message(done: &Scheduled) -> (String, String) {
    let name = &done.report_name;
    match (&done.problem, done.files.as_slice()) {
        (Some(problem), _) => (format!("“{name}” was not created"), problem.clone()),
        (None, [file]) => (format!("“{name}” is ready"), file.name.clone()),
        (None, files) => (format!("“{name}” is ready"), format!("{} files", files.len())),
    }
}
