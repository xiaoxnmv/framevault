use crate::app_state::{AppState, RuntimeSnapshot};
use crate::capture::capture_screenshot_png;
use crate::capture::muxer::ClipMetadata;
use crate::capture::ring_buffer::Bookmark;
use crate::capture::wasapi::{enumerate_audio_devices, AudioDeviceList};
use crate::config::{enumerate_drives, is_system_drive_path, save_config, AppConfig, DriveInfo};
use crate::game_detector::{
    enumerate_running_windows, resolve_app_file, ResolvedAppFile, RunningWindowInfo,
};
use crate::hotkeys::register_hotkeys;
use crate::library::{delete_clip_bundle, load_clip_bookmarks, open_in_explorer, scan_clips};
use crate::refresh_tray_menu;
use crate::window_manager::destroy_main_window;
use std::path::PathBuf;
use tauri::{AppHandle, State};
use tauri_plugin_autostart::ManagerExt;

#[tauri::command]
pub fn get_config(state: State<'_, AppState>) -> AppConfig {
    state.config.lock().clone()
}

#[tauri::command]
pub fn update_config(
    app: AppHandle,
    state: State<'_, AppState>,
    mut config: AppConfig,
) -> Result<AppConfig, String> {
    config.sanitize();
    save_config(&config)?;
    state.ring_buffer.lock().configure(
        PathBuf::from(&config.storage.cache_dir),
        config.replay.duration_seconds,
        config.replay.ram_budget_mb,
        config.replay.disk_spill_enabled,
    );
    *state.config.lock() = config.clone();
    register_hotkeys(&app, &config.hotkeys);
    let autolaunch = app.autolaunch();
    if config.automation.autostart {
        let _ = autolaunch.enable();
    } else {
        let _ = autolaunch.disable();
    }
    refresh_tray_menu(&app);
    *state.status_message.lock() = if is_system_drive_path(&config.storage.output_dir)
        || is_system_drive_path(&config.storage.cache_dir)
    {
        "配置已保存（提示：当前输出或缓存路径位于 C 盘，建议改用非系统盘）".to_string()
    } else {
        "配置已保存".to_string()
    };
    Ok(config)
}

#[tauri::command]
pub fn get_runtime_snapshot(state: State<'_, AppState>) -> RuntimeSnapshot {
    state.snapshot()
}

#[tauri::command]
pub fn get_drives() -> Vec<DriveInfo> {
    enumerate_drives()
}

#[tauri::command]
pub fn get_audio_devices() -> AudioDeviceList {
    enumerate_audio_devices()
}

#[tauri::command]
pub fn get_running_windows() -> Vec<RunningWindowInfo> {
    enumerate_running_windows()
}

#[tauri::command]
pub fn resolve_app_shortcut(path: String) -> Result<ResolvedAppFile, String> {
    resolve_app_file(&path)
}

#[tauri::command]
pub fn toggle_replay(app: AppHandle, state: State<'_, AppState>) -> RuntimeSnapshot {
    state.toggle_replay();
    refresh_tray_menu(&app);
    state.snapshot()
}

#[tauri::command]
pub fn toggle_recording(app: AppHandle, state: State<'_, AppState>) -> RuntimeSnapshot {
    state.toggle_recording();
    refresh_tray_menu(&app);
    state.snapshot()
}

#[tauri::command]
pub fn save_replay(state: State<'_, AppState>) -> Result<ClipMetadata, String> {
    state.save_replay()
}

#[tauri::command]
pub fn toggle_mic_mute(app: AppHandle, state: State<'_, AppState>) -> RuntimeSnapshot {
    state.toggle_mic_mute();
    refresh_tray_menu(&app);
    state.snapshot()
}

#[tauri::command]
pub fn take_screenshot(state: State<'_, AppState>) -> Result<String, String> {
    let out_dir = state.config.lock().storage.output_dir.clone();
    let game_name = state.active_game_name.lock().clone();
    let path = capture_screenshot_png(&out_dir, &game_name)?;
    *state.last_screenshot_path.lock() = Some(path.clone());
    *state.status_message.lock() = format!("截图已保存：{path}");
    Ok(path)
}

#[tauri::command]
pub fn add_bookmark(state: State<'_, AppState>, label: Option<String>) -> Bookmark {
    state.add_bookmark(label)
}

#[tauri::command]
pub fn list_clips(state: State<'_, AppState>) -> Vec<ClipMetadata> {
    let out_dir = state.config.lock().storage.output_dir.clone();
    scan_clips(&out_dir)
}

#[tauri::command]
pub fn get_clip_bookmarks(state: State<'_, AppState>, clip_id: String) -> Vec<Bookmark> {
    let out_dir = state.config.lock().storage.output_dir.clone();
    let clips = scan_clips(&out_dir);
    clips
        .iter()
        .find(|c| c.id == clip_id)
        .map(load_clip_bookmarks)
        .unwrap_or_default()
}

#[tauri::command]
pub fn delete_clip(state: State<'_, AppState>, clip_id: String) -> Result<(), String> {
    let out_dir = state.config.lock().storage.output_dir.clone();
    delete_clip_bundle(&out_dir, &clip_id)
}

#[tauri::command]
pub fn trim_clip(
    state: State<'_, AppState>,
    clip_id: String,
    start_ms: u64,
    end_ms: u64,
) -> Result<ClipMetadata, String> {
    let out_dir = state.config.lock().storage.output_dir.clone();
    let meta = crate::capture::recorder::trim_clip_bundle(&out_dir, &clip_id, start_ms, end_ms)?;
    *state.status_message.lock() = format!("已无损裁剪导出：{}", meta.video_path);
    Ok(meta)
}

#[tauri::command]
pub fn reveal_path(path: String) -> Result<(), String> {
    open_in_explorer(&path)
}

#[tauri::command]
pub fn set_active_context(
    state: State<'_, AppState>,
    game_name: String,
    exe_name: Option<String>,
) -> RuntimeSnapshot {
    *state.active_game_name.lock() = game_name;
    *state.active_exe_name.lock() = exe_name;
    state.snapshot()
}

#[tauri::command]
pub fn minimize_to_tray_destroy_webview(app: AppHandle) {
    destroy_main_window(&app);
}
