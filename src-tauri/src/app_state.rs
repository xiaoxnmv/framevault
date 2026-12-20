use crate::capture::encoder::{probe_encoder_capabilities, EncoderCapabilities};
use crate::capture::monitor::{enumerate_monitors, MonitorInfo};
use crate::capture::muxer::ClipMetadata;
use crate::capture::ring_buffer::{Bookmark, HybridRingBuffer, RingBufferStats};
use crate::config::{load_config, AppConfig, EffectiveSessionConfig};
use chrono::Local;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionMode {
    Idle,
    ReplayActive,
    Recording,
    ReplayAndRecording,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeSnapshot {
    pub mode: SessionMode,
    pub active_game_name: String,
    pub active_exe_name: Option<String>,
    pub effective: EffectiveSessionConfig,
    pub mic_muted: bool,
    pub buffer: RingBufferStats,
    pub last_screenshot_path: Option<String>,
    pub last_saved_clip: Option<ClipMetadata>,
    pub status_message: String,
    pub encoder_caps: EncoderCapabilities,
    pub monitors: Vec<MonitorInfo>,
}

pub struct AppState {
    pub config: Mutex<AppConfig>,
    pub mode: Mutex<SessionMode>,
    pub mic_muted: Mutex<bool>,
    pub active_game_name: Mutex<String>,
    pub active_exe_name: Mutex<Option<String>>,
    pub last_screenshot_path: Mutex<Option<String>>,
    pub last_saved_clip: Mutex<Option<ClipMetadata>>,
    pub status_message: Mutex<String>,
    pub ring_buffer: Mutex<HybridRingBuffer>,
    pub encoder_caps: EncoderCapabilities,
    pub monitors: Vec<MonitorInfo>,
    pub session_start_ms: Mutex<u64>,
}

impl AppState {
    pub fn new() -> Self {
        let cfg = load_config();
        let rb = HybridRingBuffer::new(
            PathBuf::from(&cfg.storage.cache_dir),
            cfg.replay.duration_seconds,
            cfg.replay.ram_budget_mb,
            cfg.replay.disk_spill_enabled,
        );
        let encoder_caps = probe_encoder_capabilities();
        let monitors = enumerate_monitors();

        Self {
            config: Mutex::new(cfg),
            mode: Mutex::new(SessionMode::Idle),
            mic_muted: Mutex::new(false),
            active_game_name: Mutex::new("桌面".to_string()),
            active_exe_name: Mutex::new(None),
            last_screenshot_path: Mutex::new(None),
            last_saved_clip: Mutex::new(None),
            status_message: Mutex::new("就绪（后台不创建 WebView2 可将常驻内存降至最低）".to_string()),
            ring_buffer: Mutex::new(rb),
            encoder_caps,
            monitors,
            session_start_ms: Mutex::new(0),
        }
    }

    pub fn snapshot(&self) -> RuntimeSnapshot {
        let cfg = self.config.lock().clone();
        let active_game = self.active_game_name.lock().clone();
        let active_exe = self.active_exe_name.lock().clone();
        let effective = cfg.resolve_effective_config(active_exe.as_deref(), None);
        let mode = *self.mode.lock();
        let mic_muted = *self.mic_muted.lock();
        let buffer = self.ring_buffer.lock().stats();
        let last_screenshot_path = self.last_screenshot_path.lock().clone();
        let last_saved_clip = self.last_saved_clip.lock().clone();
        let status_message = self.status_message.lock().clone();

        RuntimeSnapshot {
            mode,
            active_game_name: active_game,
            active_exe_name: active_exe,
            effective,
            mic_muted,
            buffer,
            last_screenshot_path,
            last_saved_clip,
            status_message,
            encoder_caps: self.encoder_caps.clone(),
            monitors: self.monitors.clone(),
        }
    }

    pub fn toggle_replay(&self) -> SessionMode {
        let mut mode = self.mode.lock();
        *mode = match *mode {
            SessionMode::Idle => {
                *self.status_message.lock() = "即时回放已开启".to_string();
                SessionMode::ReplayActive
            }
            SessionMode::ReplayActive => {
                *self.status_message.lock() = "即时回放已停止".to_string();
                SessionMode::Idle
            }
            SessionMode::Recording => {
                *self.status_message.lock() = "即时回放与手动录制同时运行".to_string();
                SessionMode::ReplayAndRecording
            }
            SessionMode::ReplayAndRecording => {
                *self.status_message.lock() = "已关闭即时回放，保留手动录制".to_string();
                SessionMode::Recording
            }
        };
        *mode
    }

    pub fn toggle_recording(&self) -> SessionMode {
        let mut mode = self.mode.lock();
        *mode = match *mode {
            SessionMode::Idle => {
                *self.status_message.lock() = "正在录制...".to_string();
                SessionMode::Recording
            }
            SessionMode::Recording => {
                *self.status_message.lock() = "录制已停止".to_string();
                SessionMode::Idle
            }
            SessionMode::ReplayActive => {
                *self.status_message.lock() = "即时回放与手动录制同时运行".to_string();
                SessionMode::ReplayAndRecording
            }
            SessionMode::ReplayAndRecording => {
                *self.status_message.lock() = "已停止手动录制，继续即时回放".to_string();
                SessionMode::ReplayActive
            }
        };
        *mode
    }

    pub fn add_bookmark(&self, label: Option<String>) -> Bookmark {
        let ts = *self.session_start_ms.lock();
        let now_ms = self.ring_buffer.lock().stats().buffered_duration_ms.max(ts);
        let bm = Bookmark {
            id: Uuid::new_v4().to_string(),
            label: label
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| format!("高光标记 {}", Local::now().format("%H:%M:%S"))),
            timestamp_ms: now_ms,
            created_at_iso: Local::now().to_rfc3339(),
        };
        self.ring_buffer.lock().add_bookmark(bm.clone());
        *self.status_message.lock() = format!("已添加书签：{}", bm.label);
        bm
    }
}
