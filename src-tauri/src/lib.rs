pub mod app_state;
pub mod capture;
pub mod commands;
pub mod config;
pub mod game_detector;
pub mod library;
pub mod window_manager;

use app_state::AppState;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Manager, WindowEvent};
use window_manager::{destroy_main_window, open_or_focus_main_window};

fn setup_tray(app: &tauri::AppHandle) -> tauri::Result<()> {
    let open_item = MenuItem::with_id(app, "open", "打开控制台", true, None::<&str>)?;
    let toggle_replay = MenuItem::with_id(app, "toggle_replay", "开启 / 关闭即时回放", true, None::<&str>)?;
    let toggle_record = MenuItem::with_id(app, "toggle_record", "开始 / 停止录制", true, None::<&str>)?;
    let screenshot = MenuItem::with_id(app, "screenshot", "立即截图", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let quit_item = MenuItem::with_id(app, "quit", "彻底退出", true, None::<&str>)?;

    let menu = Menu::with_items(
        app,
        &[&open_item, &sep, &toggle_replay, &toggle_record, &screenshot, &sep, &quit_item],
    )?;

    let mut builder = TrayIconBuilder::with_id("main-tray")
        .menu(&menu)
        .tooltip("LoveOp Replay")
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => {
                let _ = open_or_focus_main_window(app);
            }
            "toggle_replay" => {
                app.state::<AppState>().toggle_replay();
            }
            "toggle_record" => {
                app.state::<AppState>().toggle_recording();
            }
            "screenshot" => {
                let state = app.state::<AppState>();
                let out_dir = state.config.lock().storage.output_dir.clone();
                let game_name = state.active_game_name.lock().clone();
                if let Ok(path) = capture::capture_screenshot_png(&out_dir, &game_name) {
                    *state.last_screenshot_path.lock() = Some(path);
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
