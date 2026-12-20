use crate::app_state::AppState;
use crate::capture::{capture_screenshot, play_feedback_chime};
use crate::config::HotkeyConfig;
use crate::refresh_tray_menu;
use crate::window_manager::{destroy_main_window, open_or_focus_main_window, MAIN_WINDOW_LABEL};
use std::sync::atomic::Ordering;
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
        let state = app_handle.state::<AppState>();

        if action_id == "push_to_talk" {
            let active = event.state() == ShortcutState::Pressed;
            state.ptt_active.store(active, Ordering::Relaxed);
            return;
        }

        if event.state() != ShortcutState::Pressed {
            return;
        }

        let sound_on = state.config.lock().feedback.sound_enabled;

        match action_id {
            "save_replay" => match state.save_replay_duration(None) {
                Ok(_) => play_feedback_chime(sound_on),
                Err(err) => {
                    *state.status_message.lock() = err;
                }
            },
            "toggle_record" => {
                state.toggle_recording();
                play_feedback_chime(sound_on);
                refresh_tray_menu(&app_handle);
            }
            "screenshot" => {
                let (out_dir, game_name, sc_cfg, mon) = {
                    let cfg = state.config.lock();
                    let mon = state.selected_monitor(&cfg.video.target_monitor_id).cloned();
                    (
                        cfg.storage.output_dir.clone(),
                        state.active_game_name.lock().clone(),
                        cfg.screenshot.clone(),
                        mon,
                    )
                };
                match capture_screenshot(&out_dir, &game_name, mon.as_ref(), &sc_cfg) {
                    Ok(res) => {
                        if let Some(ref path) = res.path {
                            *state.last_screenshot_path.lock() = Some(path.clone());
                        }
                        *state.status_message.lock() = match (res.path, res.copied_to_clipboard) {
                            (Some(p), true) => format!("截图已保存并复制到剪贴板：{p}"),
                            (Some(p), false) => format!("截图已保存：{p}"),
                            (None, true) => "截图已复制到 Windows 剪贴板".to_string(),
                            (None, false) => "截图完成".to_string(),
                        };
                        play_feedback_chime(sound_on);
                    }
                    Err(err) => {
                        *state.status_message.lock() = format!("截图失败：{err}");
                    }
                }
            }
            "add_bookmark" => {
                state.add_bookmark(None);
                play_feedback_chime(sound_on);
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
    bind_one(app, &hotkeys.push_to_talk, "push_to_talk");
}
