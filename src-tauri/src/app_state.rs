use crate::capture::encoder::{probe_encoder_capabilities, EncoderCapabilities};
use crate::capture::monitor::{enumerate_monitors, MonitorInfo};
use crate::capture::muxer::ClipMetadata;
use crate::capture::recorder::{ActiveRecording, ActiveReplayBuffer};
use crate::capture::ring_buffer::{Bookmark, HybridRingBuffer, RingBufferStats};
use crate::config::{load_config, AppConfig, EffectiveSessionConfig};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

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
    pub recording_elapsed_ms: u64,
    pub speaker_level: f32,
    pub mic_level: f32,
    pub last_screenshot_path: Option<String>,
    pub last_saved_clip: Option<ClipMetadata>,
    pub status_message: String,
    pub encoder_caps: EncoderCapabilities,
    pub monitors: Vec<MonitorInfo>,
}

pub struct AppState {
    pub config: Mutex<AppConfig>,
    pub mode: Mutex<SessionMode>,
    pub mic_muted: Arc<AtomicBool>,
    pub active_game_name: Mutex<String>,
    pub active_exe_name: Mutex<Option<String>>,
    pub last_screenshot_path: Mutex<Option<String>>,
    pub last_saved_clip: Mutex<Option<ClipMetadata>>,
    pub status_message: Mutex<String>,
    pub ring_buffer: Mutex<HybridRingBuffer>,
    pub active_recording: Mutex<Option<ActiveRecording>>,
    pub active_replay: Mutex<Option<ActiveReplayBuffer>>,
    pub encoder_caps: EncoderCapabilities,
    pub monitors: Vec<MonitorInfo>,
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
            mic_muted: Arc::new(AtomicBool::new(false)),
            active_game_name: Mutex::new("桌面".to_string()),
            active_exe_name: Mutex::new(None),
            last_screenshot_path: Mutex::new(None),
            last_saved_clip: Mutex::new(None),
            status_message: Mutex::new("就绪（后台销毁 WebView2 可保持极低内存占用）".to_string()),
            ring_buffer: Mutex::new(rb),
            active_recording: Mutex::new(None),
            active_replay: Mutex::new(None),
            encoder_caps,
            monitors,
        }
    }

    fn resolve_monitor_index(&self, target_monitor_id: &str) -> usize {
        if target_monitor_id == "primary" {
            return self
                .monitors
                .iter()
                .position(|m| m.is_primary)
                .unwrap_or(0);
        }
        self.monitors
            .iter()
            .position(|m| m.id == target_monitor_id || m.device_name == target_monitor_id)
            .unwrap_or(0)
    }

    fn recompute_mode(&self) -> SessionMode {
        let has_replay = self.active_replay.lock().is_some();
        let has_rec = self.active_recording.lock().is_some();
        let mode = match (has_replay, has_rec) {
            (false, false) => SessionMode::Idle,
            (true, false) => SessionMode::ReplayActive,
            (false, true) => SessionMode::Recording,
            (true, true) => SessionMode::ReplayAndRecording,
        };
        *self.mode.lock() = mode;
        mode
    }

    pub fn snapshot(&self) -> RuntimeSnapshot {
        let cfg = self.config.lock().clone();
        let active_game = self.active_game_name.lock().clone();
        let active_exe = self.active_exe_name.lock().clone();
        let effective = cfg.resolve_effective_config(active_exe.as_deref(), None);
        let mode = *self.mode.lock();
        let mic_muted = self.mic_muted.load(Ordering::Relaxed);
        let mut buffer = self.ring_buffer.lock().stats();

        let mut speaker_level = 0.0f32;
        let mut mic_level = 0.0f32;

        if let Some(ref replay) = *self.active_replay.lock() {
            buffer.buffered_duration_ms = replay.buffered_seconds() * 1000;
            buffer.disk_used_bytes = replay.buffered_bytes() as usize;
            buffer.max_duration_ms = (replay.max_duration_secs as u64) * 1000;
            let (s, m) = replay.audio_levels();
            speaker_level = speaker_level.max(s);
            mic_level = mic_level.max(m);
        }

        let recording_elapsed_ms = if let Some(ref r) = *self.active_recording.lock() {
            if let Some(ref h) = r.sys_audio {
                speaker_level = speaker_level.max(f32::from_bits(h.level_bits.load(Ordering::Relaxed)));
            }
            if let Some(ref h) = r.mic_audio {
                mic_level = mic_level.max(f32::from_bits(h.level_bits.load(Ordering::Relaxed)));
            }
            r.started_at.elapsed().as_millis() as u64
        } else {
            0
        };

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
            recording_elapsed_ms,
            speaker_level,
            mic_level,
            last_screenshot_path,
            last_saved_clip,
            status_message,
            encoder_caps: self.encoder_caps.clone(),
            monitors: self.monitors.clone(),
        }
    }

    pub fn toggle_replay(&self) -> SessionMode {
        let existing = self.active_replay.lock().take();
        if let Some(replay) = existing {
            replay.stop();
            *self.status_message.lock() = "即时回放已停止并清理临时分片".to_string();
        } else {
            let cfg = self.config.lock().clone();
            let game_name = self.active_game_name.lock().clone();
            let exe_name = self.active_exe_name.lock().clone();
            let effective = cfg.resolve_effective_config(exe_name.as_deref(), None);
            let mon_idx = self.resolve_monitor_index(&effective.video.target_monitor_id);
            match ActiveReplayBuffer::start(
                &cfg.storage.cache_dir,
                cfg.replay.duration_seconds,
                game_name,
                exe_name,
                effective,
                &self.encoder_caps,
                mon_idx,
            ) {
                Ok(replay) => {
                    *self.active_replay.lock() = Some(replay);
                    *self.status_message.lock() = format!(
                        "即时回放已启动（{} 分钟分段环形缓存）",
                        cfg.replay.duration_seconds / 60
                    );
                }
                Err(err) => {
                    *self.status_message.lock() = format!("启动即时回放失败：{err}");
                }
            }
        }
        self.recompute_mode()
    }

    pub fn save_replay(&self) -> Result<ClipMetadata, String> {
        let out_dir = self.config.lock().storage.output_dir.clone();
        let replay_guard = self.active_replay.lock();
        let Some(ref replay) = *replay_guard else {
            return Err("即时回放未运行，无法保存".to_string());
        };
        let meta = replay.save_replay(&out_dir)?;
        drop(replay_guard);
        *self.last_saved_clip.lock() = Some(meta.clone());
        *self.status_message.lock() = format!("已保存即时回放：{}", meta.video_path);
        Ok(meta)
    }

    pub fn toggle_recording(&self) -> SessionMode {
        let existing = self.active_recording.lock().take();
        if let Some(rec) = existing {
            *self.status_message.lock() = "正在封装视频与独立音轨...".to_string();
            match rec.stop() {
                Ok(meta) => {
                    let tracks_info = if meta.separate_audio_tracks.is_empty() {
                        String::new()
                    } else {
                        format!(" + {} 条独立音轨", meta.separate_audio_tracks.len())
                    };
                    *self.status_message.lock() =
                        format!("录制完成：{}{} ", meta.video_path, tracks_info);
                    *self.last_saved_clip.lock() = Some(meta);
                }
                Err(err) => {
                    *self.status_message.lock() = format!("保存录制失败：{err}");
                }
            }
        } else {
            let cfg = self.config.lock().clone();
            let game_name = self.active_game_name.lock().clone();
            let exe_name = self.active_exe_name.lock().clone();
            let effective = cfg.resolve_effective_config(exe_name.as_deref(), None);
            let mon_idx = self.resolve_monitor_index(&effective.video.target_monitor_id);
            match ActiveRecording::start(
                &cfg.storage.output_dir,
                game_name,
                exe_name,
                effective,
                &self.encoder_caps,
                Arc::clone(&self.mic_muted),
                mon_idx,
            ) {
                Ok(rec) => {
                    *self.status_message.lock() = format!(
                        "正在录制（{} · {}）",
                        rec.game_name, rec.effective.profile_name
                    );
                    *self.active_recording.lock() = Some(rec);
                }
                Err(err) => {
                    *self.status_message.lock() = format!("启动录制失败：{err}");
                }
            }
        }
        self.recompute_mode()
    }

    pub fn toggle_mic_mute(&self) -> bool {
        let next = !self.mic_muted.load(Ordering::Relaxed);
        self.mic_muted.store(next, Ordering::Relaxed);
        *self.status_message.lock() = if next {
            "麦克风已静音".to_string()
        } else {
            "麦克风已开启".to_string()
        };
        next
    }

    pub fn add_bookmark(&self, label: Option<String>) -> Bookmark {
        if let Some(ref mut rec) = *self.active_recording.lock() {
            let bm = rec.add_bookmark(label);
            *self.status_message.lock() = format!("已在录制中添加书签：{}", bm.label);
            return bm;
        }
        if let Some(ref mut replay) = *self.active_replay.lock() {
            let bm = replay.add_bookmark(label);
            *self.status_message.lock() = format!("已在回放中添加书签：{}", bm.label);
            return bm;
        }
        let bm = Bookmark {
            id: uuid::Uuid::new_v4().to_string(),
            label: label.unwrap_or_else(|| "高光标记".to_string()),
            timestamp_ms: 0,
            created_at_iso: chrono::Local::now().to_rfc3339(),
        };
        self.ring_buffer.lock().add_bookmark(bm.clone());
        *self.status_message.lock() = format!("已添加书签：{}", bm.label);
        bm
    }
}
