pub mod app_state;
pub mod capture;
pub mod commands;
pub mod config;
pub mod game_detector;
pub mod hotkeys;
pub mod library;
pub mod window_manager;

use app_state::{AppState, SessionMode};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, WindowEvent};
use window_manager::{destroy_main_window, open_or_focus_main_window};

fn build_tray_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let state = app.state::<AppState>();
    let mode = *state.mode.lock();
    let mic_muted = state.mic_muted.load(std::sync::atomic::Ordering::Relaxed);
    let is_en = state.config.lock().language == "en-US";

    let replay_on = matches!(mode, SessionMode::ReplayActive | SessionMode::ReplayAndRecording);
    let record_on = matches!(mode, SessionMode::Recording | SessionMode::ReplayAndRecording);

    let (
        open_txt,
        replay_txt,
        save_replay_txt,
        save_30_txt,
        save_60_txt,
        record_txt,
        shot_txt,
        bm_txt,
        mic_txt,
        folder_txt,
        quit_txt,
    ) = if is_en {
        (
            "Open Console",
            if replay_on { "Pause Instant Replay" } else { "Start Instant Replay" },
            "Save Full Replay",
            "Save Last 30s",
            "Save Last 1 min",
            if record_on { "Stop Recording Now" } else { "Start Recording" },
            "Screenshot Now",
            "Add Bookmark",
            if mic_muted { "Unmute Mic" } else { "Mute Mic" },
            "Open Recordings Folder",
            "Quit Completely",
        )
    } else {
        (
            "打开控制台",
            if replay_on { "暂停即时回放" } else { "开启即时回放" },
            "保存完整回放",
            "保存最近 30 秒",
            "保存最近 1 分钟",
            if record_on { "立即停止录制" } else { "开始录制" },
            "立即截图",
            "高光打点",
            if mic_muted { "恢复麦克风" } else { "静音麦克风" },
            "打开录像目录",
            "彻底退出",
        )
    };

    let open_item = MenuItem::with_id(app, "open", open_txt, true, None::<&str>)?;
    let toggle_replay = MenuItem::with_id(app, "toggle_replay", replay_txt, true, None::<&str>)?;
    let save_30_item = MenuItem::with_id(app, "save_replay_30", save_30_txt, replay_on, None::<&str>)?;
    let save_60_item = MenuItem::with_id(app, "save_replay_60", save_60_txt, replay_on, None::<&str>)?;
    let save_replay_item = MenuItem::with_id(app, "save_replay", save_replay_txt, replay_on, None::<&str>)?;
    let toggle_record = MenuItem::with_id(app, "toggle_record", record_txt, true, None::<&str>)?;
    let screenshot = MenuItem::with_id(app, "screenshot", shot_txt, true, None::<&str>)?;
    let bookmark = MenuItem::with_id(app, "bookmark", bm_txt, true, None::<&str>)?;
    let mic = MenuItem::with_id(app, "toggle_mic", mic_txt, true, None::<&str>)?;
    let folder = MenuItem::with_id(app, "open_folder", folder_txt, true, None::<&str>)?;
    let sep1 = PredefinedMenuItem::separator(app)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let quit_item = MenuItem::with_id(app, "quit", quit_txt, true, None::<&str>)?;

    Menu::with_items(
        app,
        &[
            &open_item,
            &sep1,
            &toggle_replay,
            &save_30_item,
            &save_60_item,
            &save_replay_item,
            &toggle_record,
            &screenshot,
            &bookmark,
            &mic,
            &sep2,
            &folder,
            &quit_item,
        ],
    )
}

pub fn refresh_tray_menu(app: &AppHandle) {
    if let Some(tray) = app.tray_by_id("main-tray") {
        if let Ok(menu) = build_tray_menu(app) {
            let _ = tray.set_menu(Some(menu));
        }
    }
}

fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let menu = build_tray_menu(app)?;

    let mut builder = TrayIconBuilder::with_id("main-tray")
        .menu(&menu)
        .tooltip("FrameVault")
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => {
                let _ = open_or_focus_main_window(app);
            }
            "toggle_replay" => {
                use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
                let state = app.state::<AppState>();
                let is_running = state.active_replay.lock().is_some();
                let is_en = state.config.lock().language == "en-US";
                let (title, message) = if is_en {
                    if is_running {
                        (
                            "Confirm Pause Instant Replay",
                            "Pause and save the entire replay buffer to your library?",
                        )
                    } else {
                        (
                            "Confirm Start Instant Replay",
                            "Start Instant Replay now? It will keep a rolling buffer in the background.",
                        )
                    }
                } else if is_running {
                    (
                        "确认暂停即时回放",
                        "暂停后自动将全部缓存保存到录像库。保存失败会保留缓存。",
                    )
                } else {
                    (
                        "确认开启即时回放",
                        "确定要开启即时回放吗？开启后将在后台持续滚动缓存。",
                    )
                };
                let handle = app.clone();
                app.dialog()
                    .message(message)
                    .title(title)
                    .kind(MessageDialogKind::Warning)
                    .buttons(MessageDialogButtons::OkCancel)
                    .show(move |confirmed| {
                        if confirmed {
                            tauri::async_runtime::spawn_blocking(move || {
                                if !handle.state::<AppState>().set_replay(!is_running) {
                                    let _ = open_or_focus_main_window(&handle);
                                }
                                refresh_tray_menu(&handle);
                            });
                        }
                    });
            }
            "save_replay_30" => {
                let handle = app.clone();
                std::thread::spawn(move || {
                    let state = handle.state::<AppState>();
                    match state.save_replay_duration(Some(30)) {
                        Ok(_) => capture::play_feedback_chime(state.config.lock().feedback.sound_enabled),
                        Err(err) => *state.status_message.lock() = err,
                    }
                });
            }
            "save_replay_60" => {
                let handle = app.clone();
                std::thread::spawn(move || {
                    let state = handle.state::<AppState>();
                    match state.save_replay_duration(Some(60)) {
                        Ok(_) => capture::play_feedback_chime(state.config.lock().feedback.sound_enabled),
                        Err(err) => *state.status_message.lock() = err,
                    }
                });
            }
            "save_replay" => {
                let handle = app.clone();
                std::thread::spawn(move || {
                    let state = handle.state::<AppState>();
                    match state.save_replay_duration(None) {
                        Ok(_) => capture::play_feedback_chime(state.config.lock().feedback.sound_enabled),
                        Err(err) => *state.status_message.lock() = err,
                    }
                });
            }
            "toggle_record" => {
                let handle = app.clone();
                std::thread::spawn(move || {
                    handle.state::<AppState>().toggle_recording();
                    refresh_tray_menu(&handle);
                });
            }
            "screenshot" => {
                let state = app.state::<AppState>();
                let (out_dir, game_name, sc_cfg, mon, sound_on) = {
                    let cfg = state.config.lock();
                    let mon = state.selected_monitor(&cfg.video.target_monitor_id).cloned();
                    (
                        cfg.storage.output_dir.clone(),
                        state.active_game_name.lock().clone(),
                        cfg.screenshot.clone(),
                        mon,
                        cfg.feedback.sound_enabled,
                    )
                };
                if let Ok(res) = capture::capture_screenshot(&out_dir, &game_name, mon.as_ref(), &sc_cfg) {
                    if let Some(ref p) = res.path {
                        *state.last_screenshot_path.lock() = Some(p.clone());
                    }
                    *state.status_message.lock() = match (res.path, res.copied_to_clipboard) {
                        (Some(p), true) => format!("截图已保存并复制到剪贴板：{p}"),
                        (Some(p), false) => format!("截图已保存：{p}"),
                        (None, true) => "截图已复制到 Windows 剪贴板".to_string(),
                        (None, false) => "截图完成".to_string(),
                    };
                    capture::play_feedback_chime(sound_on);
                }
            }
            "bookmark" => {
                app.state::<AppState>().add_bookmark(None);
            }
            "toggle_mic" => {
                app.state::<AppState>().toggle_mic_mute();
                refresh_tray_menu(app);
            }
            "open_folder" => {
                let out_dir = app.state::<AppState>().config.lock().storage.output_dir.clone();
                let _ = library::open_in_explorer(&out_dir);
            }
            "quit" => {
                let handle = app.clone();
                tauri::async_runtime::spawn_blocking(move || {
                    if handle.state::<AppState>().set_replay(false) {
                        handle.exit(0);
                    } else {
                        refresh_tray_menu(&handle);
                        let _ = open_or_focus_main_window(&handle);
                    }
                });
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
                let _ = open_or_focus_main_window(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    builder.build(app)?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .try_init();

    let state = AppState::new();
    let silent_arg = std::env::args().any(|a| a == "--minimized" || a == "--silent");

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            let _ = open_or_focus_main_window(app);
        }))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--minimized"]),
        ))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .manage(state)
        .setup(move |app| {
            // Instant Replay is ON by default on launch (常开).
            let auto_start_replay = app.state::<AppState>().config.lock().replay.enabled;
            if auto_start_replay && app.state::<AppState>().active_replay.lock().is_none() {
                app.state::<AppState>().auto_replay(false);
            }
            setup_tray(app.handle())?;
            let hk = app.state::<AppState>().config.lock().hotkeys.clone();
            hotkeys::register_hotkeys(app.handle(), &hk);

            // Lightweight foreground game detector loop (1.5s interval) with real auto-record / auto-replay
            let detector_handle = app.handle().clone();
            std::thread::Builder::new()
                .name("game-detector".into())
                .spawn(move || {
                    let mut auto_recorded_rule_id: Option<String> = None;
                    let mut last_replay_key: Option<String> = None;
                    loop {
                        std::thread::sleep(std::time::Duration::from_millis(1500));
                        let windows = game_detector::enumerate_running_windows();
                        let Some(fg) = windows.into_iter().find(|w| w.is_foreground) else {
                            continue;
                        };
                        let state = detector_handle.state::<AppState>();
                        let cfg = state.config.lock().clone();
                        let matched = if cfg.automation.rules_enabled {
                            cfg.automation.game_rules.iter().find(|r| {
                                r.enabled && r.exe_name.eq_ignore_ascii_case(&fg.exe_name)
                            })
                        } else {
                            None
                        };

                        if let Some(rule) = matched {
                            let switched_game = state
                                .active_exe_name
                                .lock()
                                .as_deref()
                                .map(|e| !e.eq_ignore_ascii_case(&rule.exe_name))
                                .unwrap_or(true);

                            *state.active_game_name.lock() = rule.display_name.clone();
                            *state.active_exe_name.lock() = Some(rule.exe_name.clone());
                            *state.active_window_title.lock() = Some(fg.title.clone());
                            *state.active_window_hwnd.lock() = Some(fg.hwnd);
                            *state.active_monitor_override.lock() = fg.monitor_device_name.clone();
                            state.privacy_paused.store(false, std::sync::atomic::Ordering::Relaxed);

                            let want_replay = matches!(
                                rule.action,
                                config::GameRuleAction::Replay | config::GameRuleAction::Both
                            );
                            let want_record = matches!(
                                rule.action,
                                config::GameRuleAction::Record | config::GameRuleAction::Both
                            );

                            let replay_key = format!(
                                "{}@{}",
                                rule.exe_name,
                                fg.monitor_device_name.as_deref().unwrap_or("primary")
                            );

                            if want_replay {
                                if state.active_replay.lock().is_none() {
                                    state.auto_replay(false);
                                    last_replay_key = Some(replay_key);
                                    refresh_tray_menu(&detector_handle);
                                } else if switched_game || last_replay_key.as_deref() != Some(&replay_key) {
                                    // Restart Instant Replay cleanly onto the game's monitor & profile!
                                    state.auto_replay(true);
                                    last_replay_key = Some(replay_key);
                                    refresh_tray_menu(&detector_handle);
                                }
                            }
                            if want_record && state.active_recording.lock().is_none() {
                                auto_recorded_rule_id = Some(rule.id.clone());
                                state.toggle_recording();
                                refresh_tray_menu(&detector_handle);
                            }
                        } else if cfg.automation.auto_detect_fullscreen_games && fg.is_fullscreen_like {
                            let name = fg.exe_name.trim_end_matches(".exe").to_string();
                            let switched_game = state
                                .active_exe_name
                                .lock()
                                .as_deref()
                                .map(|e| !e.eq_ignore_ascii_case(&fg.exe_name))
                                .unwrap_or(true);

                            *state.active_game_name.lock() = name;
                            *state.active_exe_name.lock() = Some(fg.exe_name.clone());
                            *state.active_window_title.lock() = Some(fg.title.clone());
                            *state.active_window_hwnd.lock() = Some(fg.hwnd);
                            *state.active_monitor_override.lock() = fg.monitor_device_name.clone();
                            state.privacy_paused.store(false, std::sync::atomic::Ordering::Relaxed);

                            let replay_key = format!(
                                "{}@{}",
                                fg.exe_name,
                                fg.monitor_device_name.as_deref().unwrap_or("primary")
                            );
                            if cfg.replay.enabled {
                                if state.active_replay.lock().is_none() {
                                    state.auto_replay(false);
                                    last_replay_key = Some(replay_key);
                                    refresh_tray_menu(&detector_handle);
                                } else if switched_game || last_replay_key.as_deref() != Some(&replay_key) {
                                    // Restart Instant Replay onto the fullscreen game's exact monitor!
                                    state.auto_replay(true);
                                    last_replay_key = Some(replay_key);
                                    refresh_tray_menu(&detector_handle);
                                }
                            }
                        } else if !fg.exe_name.eq_ignore_ascii_case("loveop-replay.exe") {
                            // If a previous auto-started game recording is active and user left the game, stop it cleanly.
                            if auto_recorded_rule_id.is_some() && state.active_recording.lock().is_some() {
                                auto_recorded_rule_id = None;
                                state.toggle_recording();
                                refresh_tray_menu(&detector_handle);
                            }
                            *state.active_window_title.lock() = None;
                            *state.active_window_hwnd.lock() = None;
                            *state.active_monitor_override.lock() = None;
                            if last_replay_key.is_some() && cfg.replay.enabled {
                                last_replay_key = None;
                            }
                            if cfg.automation.privacy_pause_on_desktop {
                                state.privacy_paused.store(true, std::sync::atomic::Ordering::Relaxed);
                            } else {
                                state.privacy_paused.store(false, std::sync::atomic::Ordering::Relaxed);
                            }
                        }
                    }
                })
                .ok();

            if !silent_arg {
                let _ = open_or_focus_main_window(app.handle());
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let destroy = window
                    .app_handle()
                    .state::<AppState>()
                    .config
                    .lock()
                    .automation
                    .destroy_webview_on_close;
                if destroy {
                    api.prevent_close();
                    let handle = window.app_handle().clone();
                    let _ = window.app_handle().run_on_main_thread(move || {
                        destroy_main_window(&handle);
                    });
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_config,
            commands::update_config,
            commands::get_runtime_snapshot,
            commands::get_drives,
            commands::get_audio_devices,
            commands::get_running_windows,
            commands::resolve_app_shortcut,
            commands::toggle_replay,
            commands::save_replay,
            commands::save_replay_duration,
            commands::toggle_recording,
            commands::toggle_mic_mute,
            commands::take_screenshot,
            commands::add_bookmark,
            commands::list_clips,
            commands::get_clip_bookmarks,
            commands::update_clip_info,
            commands::batch_delete_clips_cmd,
            commands::export_bookmarks,
            commands::export_config_json,
            commands::import_config_json,
            commands::reset_config,
            commands::delete_clip,
            commands::trim_clip,
            commands::reveal_path,
            commands::set_active_context,
            commands::minimize_to_tray_destroy_webview,
        ])
        .build(tauri::generate_context!())
        .expect("error while building FrameVault")
        .run(|_app_handle, event| {
            // In Tauri v2, destroying the last WebView2 window triggers ExitRequested with code == None.
            // Keep the native tray daemon alive unless the user explicitly clicked "Quit" (app.exit(0)).
            if let tauri::RunEvent::ExitRequested { api, code, .. } = event {
                if code.is_none() {
                    api.prevent_exit();
                }
            }
        });
}
