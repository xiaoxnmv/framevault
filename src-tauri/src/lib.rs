pub mod app_state;
pub mod capture;
pub mod commands;
pub mod config;
pub mod game_detector;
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
    let mic_muted = *state.mic_muted.lock();
    let is_en = state.config.lock().language == "en-US";

    let replay_on = matches!(mode, SessionMode::ReplayActive | SessionMode::ReplayAndRecording);
    let record_on = matches!(mode, SessionMode::Recording | SessionMode::ReplayAndRecording);

    let (
        open_txt,
        replay_txt,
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
        .tooltip("LoveOp Replay")
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => {
                let _ = open_or_focus_main_window(app);
            }
            "toggle_replay" => {
                app.state::<AppState>().toggle_replay();
                refresh_tray_menu(app);
            }
            "toggle_record" => {
                app.state::<AppState>().toggle_recording();
                refresh_tray_menu(app);
            }
            "screenshot" => {
                let state = app.state::<AppState>();
                let out_dir = state.config.lock().storage.output_dir.clone();
                let game_name = state.active_game_name.lock().clone();
                if let Ok(path) = capture::capture_screenshot_png(&out_dir, &game_name) {
                    *state.last_screenshot_path.lock() = Some(path.clone());
                    *state.status_message.lock() = format!("截图已保存：{path}");
                }
            }
            "bookmark" => {
                app.state::<AppState>().add_bookmark(None);
            }
            "toggle_mic" => {
                let state = app.state::<AppState>();
                let mut muted = state.mic_muted.lock();
                *muted = !*muted;
                *state.status_message.lock() = if *muted {
                    "麦克风已静音".to_string()
                } else {
                    "麦克风已开启".to_string()
                };
                drop(muted);
                refresh_tray_menu(app);
            }
            "open_folder" => {
                let out_dir = app.state::<AppState>().config.lock().storage.output_dir.clone();
                let _ = library::open_in_explorer(&out_dir);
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
            setup_tray(app.handle())?;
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
                    destroy_main_window(window.app_handle());
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_config,
            commands::update_config,
            commands::get_runtime_snapshot,
            commands::get_drives,
            commands::get_running_windows,
            commands::resolve_app_shortcut,
            commands::toggle_replay,
            commands::toggle_recording,
            commands::toggle_mic_mute,
            commands::take_screenshot,
            commands::add_bookmark,
            commands::list_clips,
            commands::get_clip_bookmarks,
            commands::delete_clip,
            commands::reveal_path,
            commands::set_active_context,
            commands::minimize_to_tray_destroy_webview,
        ])
        .run(tauri::generate_context!())
        .expect("error while running LoveOp Replay");
}
