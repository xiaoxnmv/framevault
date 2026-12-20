use crate::app_state::{AppState, RuntimeSnapshot};
use crate::capture::{capture_screenshot, play_feedback_chime};
use crate::capture::muxer::ClipMetadata;
use crate::capture::ring_buffer::Bookmark;
use crate::capture::wasapi::{enumerate_audio_devices, AudioDeviceList};
use crate::config::{enumerate_drives, is_system_drive_path, save_config, AppConfig, DriveInfo};
use crate::game_detector::{
    enumerate_running_windows, resolve_app_file, ResolvedAppFile, RunningWindowInfo,
};
use crate::hotkeys::register_hotkeys;
use crate::library::{
    batch_delete_clips, delete_clip_bundle, export_clip_bookmarks, load_clip_bookmarks,
    open_in_explorer, scan_clips, update_clip_details, BatchDeleteResult,
};
use crate::refresh_tray_menu;
use crate::window_manager::destroy_main_window;
use std::path::PathBuf;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_autostart::ManagerExt;

#[tauri::command]
pub fn get_config(app: AppHandle, state: State<'_, AppState>) -> AppConfig {
    let mut cfg = state.config.lock().clone();
    // Sync displayed autostart checkbox with real OS registry state.
    if let Ok(enabled) = app.autolaunch().is_enabled() {
        cfg.automation.autostart = enabled;
        state.config.lock().automation.autostart = enabled;
    }
    cfg
}

#[tauri::command]
pub fn update_config(
    app: AppHandle,
    state: State<'_, AppState>,
    mut config: AppConfig,
) -> Result<AppConfig, String> {
    config.sanitize();
    let autolaunch = app.autolaunch();
    let autostart_err = if config.automation.autostart {
        autolaunch.enable().err().map(|e| format!("开机自启开启失败：{e}"))
    } else {
        autolaunch.disable().err().map(|e| format!("开机自启关闭失败：{e}"))
    };
    if let Ok(actual) = autolaunch.is_enabled() {
        config.automation.autostart = actual;
    }
    save_config(&config)?;
    state.ring_buffer.lock().configure(
        PathBuf::from(&config.storage.cache_dir),
        config.replay.duration_seconds,
        config.replay.ram_budget_mb,
        config.replay.disk_spill_enabled,
    );
    *state.config.lock() = config.clone();
    register_hotkeys(&app, &config.hotkeys);
    refresh_tray_menu(&app);
    *state.status_message.lock() = if let Some(err) = autostart_err {
        err
    } else if is_system_drive_path(&config.storage.output_dir)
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
pub async fn toggle_replay(app: AppHandle, enabled: bool) -> Result<RuntimeSnapshot, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        state.set_replay(enabled);
        refresh_tray_menu(&app);
        state.snapshot()
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn toggle_recording(app: AppHandle) -> Result<RuntimeSnapshot, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        state.toggle_recording();
        refresh_tray_menu(&app);
        state.snapshot()
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn save_replay(app: AppHandle) -> Result<ClipMetadata, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let sound_on = state.config.lock().feedback.sound_enabled;
        let meta = state.save_replay()?;
        play_feedback_chime(sound_on);
        Ok(meta)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn save_replay_duration(
    app: AppHandle,
    last_seconds: Option<u32>,
) -> Result<ClipMetadata, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let sound_on = state.config.lock().feedback.sound_enabled;
        let meta = state.save_replay_duration(last_seconds)?;
        play_feedback_chime(sound_on);
        Ok(meta)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn toggle_mic_mute(app: AppHandle, state: State<'_, AppState>) -> RuntimeSnapshot {
    state.toggle_mic_mute();
    refresh_tray_menu(&app);
    state.snapshot()
}

#[tauri::command]
pub fn take_screenshot(state: State<'_, AppState>) -> Result<String, String> {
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
    let res = capture_screenshot(&out_dir, &game_name, mon.as_ref(), &sc_cfg)?;
    if let Some(ref p) = res.path {
        *state.last_screenshot_path.lock() = Some(p.clone());
    }
    let msg = match (&res.path, res.copied_to_clipboard) {
        (Some(p), true) => format!("截图已保存并复制到剪贴板：{p}"),
        (Some(p), false) => format!("截图已保存：{p}"),
        (None, true) => "截图已复制到 Windows 剪贴板".to_string(),
        (None, false) => "截图完成".to_string(),
    };
    *state.status_message.lock() = msg.clone();
    play_feedback_chime(sound_on);
    Ok(res.path.unwrap_or(msg))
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
pub fn update_clip_info(
    state: State<'_, AppState>,
    clip_id: String,
    title: Option<String>,
    tags: Vec<String>,
    favorite: bool,
) -> Result<ClipMetadata, String> {
    let out_dir = state.config.lock().storage.output_dir.clone();
    update_clip_details(&out_dir, &clip_id, title, tags, favorite)
}

#[tauri::command]
pub fn batch_delete_clips_cmd(
    state: State<'_, AppState>,
    clip_ids: Vec<String>,
) -> Result<BatchDeleteResult, String> {
    let out_dir = state.config.lock().storage.output_dir.clone();
    batch_delete_clips(&out_dir, &clip_ids)
}

#[tauri::command]
pub fn export_bookmarks(
    state: State<'_, AppState>,
    clip_id: String,
    format: String,
) -> Result<String, String> {
    let out_dir = state.config.lock().storage.output_dir.clone();
    export_clip_bookmarks(&out_dir, &clip_id, &format)
}

#[tauri::command]
pub fn export_config_json(state: State<'_, AppState>) -> Result<String, String> {
    serde_json::to_string_pretty(&*state.config.lock())
        .map_err(|e| format!("导出配置失败: {e}"))
}

#[tauri::command]
pub fn import_config_json(
    app: AppHandle,
    state: State<'_, AppState>,
    raw_json: String,
) -> Result<AppConfig, String> {
    let mut cfg: AppConfig =
        serde_json::from_str(&raw_json).map_err(|e| format!("配置文件格式无效: {e}"))?;
    cfg.sanitize();
    save_config(&cfg)?;
    *state.config.lock() = cfg.clone();
    register_hotkeys(&app, &cfg.hotkeys);
    refresh_tray_menu(&app);
    Ok(cfg)
}

#[tauri::command]
pub fn reset_config(app: AppHandle, state: State<'_, AppState>) -> Result<AppConfig, String> {
    let cfg = AppConfig::default();
    save_config(&cfg)?;
    *state.config.lock() = cfg.clone();
    register_hotkeys(&app, &cfg.hotkeys);
    refresh_tray_menu(&app);
    Ok(cfg)
}

#[tauri::command]
pub fn delete_clip(state: State<'_, AppState>, clip_id: String) -> Result<(), String> {
    let out_dir = state.config.lock().storage.output_dir.clone();
    delete_clip_bundle(&out_dir, &clip_id)
}

#[tauri::command]
pub async fn trim_clip(
    app: AppHandle,
    clip_id: String,
    start_ms: u64,
    end_ms: u64,
) -> Result<ClipMetadata, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let out_dir = state.config.lock().storage.output_dir.clone();
        let meta =
            crate::capture::recorder::trim_clip_bundle(&out_dir, &clip_id, start_ms, end_ms)?;
        *state.status_message.lock() = format!("已无损裁剪导出：{}", meta.video_path);
        Ok(meta)
    })
    .await
    .map_err(|e| e.to_string())?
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
    // Defer destroy slightly so the IPC call returns cleanly before tearing down its own WebView2.
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(40));
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || {
            destroy_main_window(&handle);
        });
    });
}
