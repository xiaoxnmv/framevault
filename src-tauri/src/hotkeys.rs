use crate::app_state::AppState;
use crate::capture;
use crate::config::HotkeyConfig;
use crate::refresh_tray_menu;
use crate::window_manager::{destroy_main_window, open_or_focus_main_window, MAIN_WINDOW_LABEL};
use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

fn bind_one(app: &AppHandle, accel: &str, action_id: &'static str) {
    let trimmed = accel.trim();
    if trimmed.is_empty() {
        return;
    }
    let Ok(shortcut) = trimmed.parse::<Shortcut>() else {
        return;
    };
    let app_handle = app.clone();
    let _ = app.global_shortcut().on_shortcut(shortcut, move |_app, _sc, event| {
        if event.state() != ShortcutState::Pressed {
            return;
        }
        let state = app_handle.state::<AppState>();
        match action_id {
            "save_replay" => {
                if let Err(err) = state.save_replay() {
                    *state.status_message.lock() = err;
                }
            }
            "toggle_record" => {
                state.toggle_recording();
                refresh_tray_menu(&app_handle);
            }
            "screenshot" => {
                let out_dir = state.config.lock().storage.output_dir.clone();
                let game_name = state.active_game_name.lock().clone();
                match capture::capture_screenshot_png(&out_dir, &game_name) {
                    Ok(path) => {
                        *state.last_screenshot_path.lock() = Some(path.clone());
                        *state.status_message.lock() = format!("截图已保存：{path}");
                    }
                    Err(err) => {
                        *state.status_message.lock() = format!("截图失败：{err}");
                    }
                }
            }
            "add_bookmark" => {
                state.add_bookmark(None);
            }
            "toggle_window" => {
                if app_handle.get_webview_window(MAIN_WINDOW_LABEL).is_some() {
                    destroy_main_window(&app_handle);
                } else {
                    let _ = open_or_focus_main_window(&app_handle);
                }
            }
            "toggle_mic_mute" => {
                state.toggle_mic_mute();
                refresh_tray_menu(&app_handle);
            }
            _ => {}
        }
    });
}

pub fn register_hotkeys(app: &AppHandle, hotkeys: &HotkeyConfig) {
    let _ = app.global_shortcut().unregister_all();
    bind_one(app, &hotkeys.save_replay, "save_replay");
    bind_one(app, &hotkeys.toggle_record, "toggle_record");
    bind_one(app, &hotkeys.screenshot, "screenshot");
    bind_one(app, &hotkeys.add_bookmark, "add_bookmark");
    bind_one(app, &hotkeys.toggle_window, "toggle_window");
    bind_one(app, &hotkeys.toggle_mic_mute, "toggle_mic_mute");
}
