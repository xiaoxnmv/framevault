use crate::capture::encoder::EncoderCapabilities;
use crate::capture::muxer::{
    allocate_clip_directory, allocate_clip_directory_named, build_audio_track_flags,
    render_naming_template, write_clip_bookmarks, write_clip_meta, AudioTrackFile, ClipMetadata,
};
use crate::capture::ring_buffer::Bookmark;
use crate::capture::wasapi::{start_wasapi_capture, WasapiCaptureHandle, WasapiSource};
use crate::config::{
    EffectiveSessionConfig, EncoderPreset, MicMode, RateControlMode, SeparateAudioFormat,
    VideoCodec, VideoContainer,
};
use chrono::Local;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use uuid::Uuid;

#[cfg(windows)]
use std::os::windows::process::CommandExt;
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn ffmpeg_cmd() -> Command {
    let mut cmd = Command::new("ffmpeg");
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    cmd
}

pub fn pick_video_encoder(codec: VideoCodec, caps: &EncoderCapabilities) -> &'static str {
    let has_nvenc = caps.preferred_backend.contains("NVENC");
    let has_qsv = caps.preferred_backend.contains("QSV");
    let has_amf = caps.preferred_backend.contains("AMF");

    match codec {
        VideoCodec::Av1 if caps.av1 => {
            if has_nvenc {
                "av1_nvenc"
            } else if has_amf {
                "av1_amf"
            } else {
                "av1_qsv"
            }
        }
        VideoCodec::Hevc if caps.hevc => {
            if has_nvenc {
                "hevc_nvenc"
            } else if has_amf {
                "hevc_amf"
            } else if has_qsv {
                "hevc_qsv"
            } else {
                "libx265"
            }
        }
        _ => {
            if has_nvenc {
                "h264_nvenc"
            } else if has_amf {
                "h264_amf"
            } else if has_qsv {
                "h264_qsv"
            } else {
                "libx264"
            }
        }
    }
}

fn container_ext(container: VideoContainer) -> &'static str {
    match container {
        VideoContainer::Mp4 => "mp4",
        VideoContainer::Mkv => "mkv",
    }
}

fn transcode_wav_if_needed(
    wav_path: &Path,
    fmt: SeparateAudioFormat,
    audio_bitrate_kbps: u32,
) -> Result<PathBuf, String> {
    if fmt == SeparateAudioFormat::Wav {
        return Ok(wav_path.to_path_buf());
    }
    let target = wav_path.with_extension(fmt.extension());
    let mut cmd = ffmpeg_cmd();
    cmd.args(["-y", "-hide_banner", "-loglevel", "error", "-i"])
        .arg(wav_path);
    match fmt {
        SeparateAudioFormat::Flac => {
            cmd.args(["-c:a", "flac"]);
        }
        SeparateAudioFormat::Aac => {
            cmd.args(["-c:a", "aac", "-b:a", &format!("{}k", audio_bitrate_kbps)]);
        }
        SeparateAudioFormat::Wav => unreachable!(),
    }
    let status = cmd
        .arg(&target)
        .status()
        .map_err(|e| format!("转换独立音频格式失败: {e}"))?;
    if !status.success() {
        // Keep WAV fallback instead of losing audio!
        return Ok(wav_path.to_path_buf());
    }
    let _ = fs::remove_file(wav_path);
    Ok(target)
}

fn extract_thumbnail(video_path: &Path, thumb_path: &Path) -> bool {
    let mut cmd = ffmpeg_cmd();
    cmd.args([
        "-y",
        "-hide_banner",
        "-loglevel",
        "error",
        "-i",
    ])
    .arg(video_path)
    .args(["-frames:v", "1", "-q:v", "4", "-vf", "scale=640:-1"])
    .arg(thumb_path);
    cmd.status().map(|s| s.success()).unwrap_or(false) && thumb_path.is_file()
}

fn probe_duration_ms(video_path: &Path, fallback_ms: u64) -> u64 {
    let mut cmd = Command::new("ffprobe");
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let out = cmd
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
        ])
        .arg(video_path)
        .output();
    if let Ok(o) = out {
        if let Ok(s) = String::from_utf8(o.stdout) {
            if let Ok(secs) = s.trim().parse::<f64>() {
                if secs > 0.0 {
                    return (secs * 1000.0).round() as u64;
                }
            }
        }
    }
    fallback_ms
}

fn graceful_stop_ffmpeg(mut child: Child) {
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(b"q\n");
        let _ = stdin.flush();
    }
    for _ in 0..40 {
        if let Ok(Some(_)) = child.try_wait() {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = child.kill();
    let _ = child.wait();
}

pub struct ActiveRecording {
    pub id: String,
    pub game_name: String,
    pub exe_name: Option<String>,
    pub clip_dir: PathBuf,
    pub raw_video_path: PathBuf,
    pub effective: EffectiveSessionConfig,
    pub started_at: Instant,
    pub video_child: Child,
    pub wgc: Option<crate::capture::wgc::WgcCaptureHandle>,
    pub sys_audio: Option<WasapiCaptureHandle>,
    pub mic_audio: Option<WasapiCaptureHandle>,
    pub bookmarks: Vec<Bookmark>,
}

impl ActiveRecording {
    pub fn start(
        output_dir: &str,
        naming_template: &str,
        game_name: String,
        exe_name: Option<String>,
        effective: EffectiveSessionConfig,
        caps: &EncoderCapabilities,
        mic_muted: Arc<AtomicBool>,
        ptt_active: Arc<AtomicBool>,
        monitor_index: usize,
        window_title: Option<String>,
        window_hwnd: Option<isize>,
    ) -> Result<Self, String> {
        let (w, h) = effective.video.resolution.dimensions();
        let fps = effective.video.fps.clamp(30, 120);
        let folder_name = render_naming_template(naming_template, &game_name, w, h, fps);
        let clip_dir = allocate_clip_directory_named(output_dir, &game_name, &folder_name)?;
        let ext = container_ext(effective.video.container);
        let raw_video_path = clip_dir.join(format!("clip_raw.{ext}"));
        let encoder = pick_video_encoder(effective.video.codec, caps);

        // If Window capture target is selected, prefer native Windows Graphics Capture (WGC) on HWND,
        // then gdigrab on title, then ddagrab on monitor.
        let mut child_opt = None;
        let mut wgc_handle = None;
        if effective.capture_target == crate::config::CaptureTargetKind::Window {
            if let Some(hwnd) = window_hwnd.filter(|&h| h != 0) {
                match spawn_wgc_recording(&raw_video_path, &effective.video, encoder, hwnd) {
                    Ok((c, wgc)) => {
                        child_opt = Some(c);
                        wgc_handle = Some(wgc);
                    }
                    Err(err) => {
                        tracing::warn!("WGC 窗口录制启动失败，回退至 gdigrab/ddagrab: {err}");
                    }
                }
            }
            if child_opt.is_none() {
                if let Some(ref title) = window_title {
                    let trimmed = title.trim();
                    if !trimmed.is_empty() {
                        if let Ok(mut c) = spawn_gdigrab_fallback(
                            &raw_video_path,
                            &effective.video,
                            encoder,
                            &format!("title={trimmed}"),
                        ) {
                            std::thread::sleep(Duration::from_millis(120));
                            if matches!(c.try_wait(), Ok(None)) {
                                child_opt = Some(c);
                            } else {
                                let _ = c.kill();
                            }
                        }
                    }
                }
            }
        }
        // Otherwise use DXGI Desktop Duplication (ddagrab) on the exact selected monitor, fallback to gdigrab desktop.
        let child = match child_opt {
            Some(c) => c,
            None => spawn_video_capture(&raw_video_path, &effective.video, encoder, monitor_index)
                .or_else(|_| spawn_gdigrab_fallback(&raw_video_path, &effective.video, encoder, "desktop"))
                .map_err(|e| format!("启动视频捕获失败: {e}"))?,
        };

        let want_sys = effective.audio.game.is_enabled() || effective.audio.system.is_enabled();
        let want_mic = effective.audio.mic.is_enabled() && effective.audio.mic_mode != MicMode::Muted;
        let mic_ptt = if effective.audio.mic_mode == MicMode::PushToTalk {
            Some(ptt_active)
        } else {
            None
        };

        let sys_audio = if want_sys {
            let wav = clip_dir.join("clip_game.wav");
            match start_wasapi_capture(
                WasapiSource::SystemLoopback,
                effective.audio.output_device_id.clone(),
                wav,
                None,
                effective.audio.game_gain_pct,
                None,
            ) {
                Ok(h) => Some(h),
                Err(err) => {
                    tracing::warn!("系统声音捕获启动失败: {err}");
                    None
                }
            }
        } else {
            None
        };

        let mic_audio = if want_mic {
            let wav = clip_dir.join("clip_mic.wav");
            match start_wasapi_capture(
                WasapiSource::Microphone,
                effective.audio.input_device_id.clone(),
                wav,
                Some(mic_muted),
                effective.audio.mic_gain_pct,
                mic_ptt,
            ) {
                Ok(h) => Some(h),
                Err(err) => {
                    tracing::warn!("麦克风捕获启动失败: {err}");
                    None
                }
            }
        } else {
            None
        };

        Ok(Self {
            id: Uuid::new_v4().to_string(),
            game_name,
            exe_name,
            clip_dir,
            raw_video_path,
            effective,
            started_at: Instant::now(),
            video_child: child,
            wgc: wgc_handle,
            sys_audio,
            mic_audio,
            bookmarks: Vec::new(),
        })
    }

    pub fn add_bookmark(&mut self, label: Option<String>) -> Bookmark {
        let elapsed_ms = self.started_at.elapsed().as_millis() as u64;
        let bm = Bookmark {
            id: Uuid::new_v4().to_string(),
            label: label
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| format!("高光标记 {}", Local::now().format("%H:%M:%S"))),
            timestamp_ms: elapsed_ms,
            created_at_iso: Local::now().to_rfc3339(),
        };
        self.bookmarks.push(bm.clone());
        bm
    }

    pub fn stop(mut self) -> Result<ClipMetadata, String> {
        let elapsed_ms = self.started_at.elapsed().as_millis() as u64;
        if let Some(wgc) = self.wgc.take() {
            wgc.stop();
        }
        graceful_stop_ffmpeg(self.video_child);

        let sys_wav = self.sys_audio.and_then(|h| {
            let p = h.output_wav.clone();
            let bytes = h.stop().ok().unwrap_or(0);
            if bytes > 0 && p.is_file() { Some(p) } else { let _ = fs::remove_file(&p); None }
        });

        let mic_wav = self.mic_audio.and_then(|h| {
            let p = h.output_wav.clone();
            let bytes = h.stop().ok().unwrap_or(0);
            if bytes > 0 && p.is_file() { Some(p) } else { let _ = fs::remove_file(&p); None }
        });

        let ext = container_ext(self.effective.video.container);
        let final_video = self.clip_dir.join(format!("clip.{ext}"));
        let routing = &self.effective.audio;

        let embed_sys = (routing.game.embeds_in_video() || routing.system.embeds_in_video())
            && sys_wav.is_some();
        let embed_mic = routing.mic.embeds_in_video() && mic_wav.is_some();

        // Finalize video container: pure video-only if no track is set to Embed!
        if !embed_sys && !embed_mic {
            fs::rename(&self.raw_video_path, &final_video)
                .map_err(|e| format!("移动最终视频失败: {e}"))?;
        } else {
            mux_video_and_embedded_audio(
                &self.raw_video_path,
                sys_wav.as_deref().filter(|_| embed_sys),
                mic_wav.as_deref().filter(|_| embed_mic),
                &final_video,
                routing.audio_bitrate_kbps,
            )?;
            let _ = fs::remove_file(&self.raw_video_path);
        }

        // Export standalone separated audio files as requested!
        let mut separate_audio_tracks = Vec::new();
        let want_sep_sys =
            routing.game.writes_separate() || routing.system.writes_separate();
        if let Some(ref wav) = sys_wav {
            if want_sep_sys {
                let source_name = if routing.game.writes_separate() {
                    "game"
                } else {
                    "system"
                };
                let out_path = transcode_wav_if_needed(
                    wav,
                    routing.separate_format,
                    routing.audio_bitrate_kbps,
                )?;
                separate_audio_tracks.push(AudioTrackFile {
                    source: source_name.to_string(),
                    path: out_path.to_string_lossy().to_string(),
                    format: out_path
                        .extension()
                        .and_then(|e| e.to_str())
                        .unwrap_or("wav")
                        .to_string(),
                    embedded_in_video: embed_sys,
                });
            } else {
                let _ = fs::remove_file(wav);
            }
        }

        if let Some(ref wav) = mic_wav {
            if routing.mic.writes_separate() {
                let out_path = transcode_wav_if_needed(
                    wav,
                    routing.separate_format,
                    routing.audio_bitrate_kbps,
                )?;
                separate_audio_tracks.push(AudioTrackFile {
                    source: "mic".to_string(),
                    path: out_path.to_string_lossy().to_string(),
                    format: out_path
                        .extension()
                        .and_then(|e| e.to_str())
                        .unwrap_or("wav")
                        .to_string(),
                    embedded_in_video: embed_mic,
                });
            } else {
                let _ = fs::remove_file(wav);
            }
        }

        let thumb_path_buf = self.clip_dir.join("clip_thumb.jpg");
        let thumb_path = if extract_thumbnail(&final_video, &thumb_path_buf) {
            Some(thumb_path_buf.to_string_lossy().to_string())
        } else {
            None
        };

        let bookmarks_path = if !self.bookmarks.is_empty() {
            let bp = self.clip_dir.join("clip_bookmarks.json");
            let _ = write_clip_bookmarks(&bp, &self.bookmarks);
            Some(bp.to_string_lossy().to_string())
        } else {
            None
        };

        let duration_ms = probe_duration_ms(&final_video, elapsed_ms);
        let size_bytes = fs::metadata(&final_video).map(|m| m.len()).unwrap_or(0);
        let (cfg_embedded, cfg_has_mic, cfg_mic_emb) = build_audio_track_flags(routing);
        let (w, h) = self.effective.video.resolution.dimensions();

        let meta = ClipMetadata {
            id: self.id,
            game_name: self.game_name,
            exe_name: self.exe_name,
            created_at_iso: Local::now().to_rfc3339(),
            duration_ms,
            container: self.effective.video.container,
            codec: self.effective.video.codec,
            width: w,
            height: h,
            fps: self.effective.video.fps,
            video_path: final_video.to_string_lossy().to_string(),
            thumb_path,
            bookmarks_path,
            bookmark_count: self.bookmarks.len(),
            has_embedded_audio: cfg_embedded && (embed_sys || embed_mic),
            has_mic_track: cfg_has_mic && mic_wav.is_some(),
            mic_embedded: cfg_mic_emb && embed_mic,
            separate_audio_tracks,
            profile_name: self.effective.profile_name,
            size_bytes,
            title: None,
            tags: Vec::new(),
            favorite: false,
        };

        write_clip_meta(&self.clip_dir.join("clip_meta.json"), &meta)?;
        Ok(meta)
    }
}

fn append_encoder_rate_args(
    cmd: &mut Command,
    video: &crate::config::VideoConfig,
    encoder: &str,
) {
    let is_nvenc = encoder.contains("nvenc");
    if is_nvenc {
        let preset = match video.encoder_preset {
            EncoderPreset::Fast => "p2",
            EncoderPreset::Balanced => "p4",
            EncoderPreset::Quality => "p6",
        };
        cmd.args(["-preset", preset]);
        match video.rate_control {
            RateControlMode::Cbr => {
                let b = format!("{}k", video.bitrate_kbps);
                cmd.args(["-rc", "cbr", "-b:v", &b, "-maxrate", &b, "-bufsize", &b]);
            }
            RateControlMode::Vbr => {
                let b = format!("{}k", video.bitrate_kbps);
                let max = format!("{}k", (video.bitrate_kbps as f64 * 1.35) as u32);
                cmd.args(["-rc", "vbr", "-b:v", &b, "-maxrate", &max]);
            }
            RateControlMode::Cqp => {
                let qp = video.cqp_level.clamp(14, 36).to_string();
                cmd.args(["-rc", "constqp", "-qp", &qp]);
            }
        }
    } else {
        match video.rate_control {
            RateControlMode::Cqp => {
                let qp = video.cqp_level.clamp(14, 36).to_string();
                cmd.args(["-crf", &qp]);
            }
            _ => {
                cmd.args(["-b:v", &format!("{}k", video.bitrate_kbps)]);
            }
        }
    }
}

fn spawn_video_capture(
    out_path: &Path,
    video: &crate::config::VideoConfig,
    encoder: &str,
    monitor_index: usize,
) -> Result<Child, String> {
    let (width, height) = video.resolution.dimensions();
    let fps = video.fps.clamp(30, 120);
    let draw_mouse = if video.draw_mouse { 1 } else { 0 };
    let mut cmd = ffmpeg_cmd();
    let filter = format!(
        "ddagrab=output_idx={monitor_index}:framerate={fps}:draw_mouse={draw_mouse},hwdownload,format=bgra,scale={width}:{height}:flags=fast_bilinear,format=yuv420p"
    );
    cmd.args([
        "-y",
        "-hide_banner",
        "-loglevel",
        "error",
        "-f",
        "lavfi",
        "-i",
        &filter,
        "-c:v",
        encoder,
    ]);
    append_encoder_rate_args(&mut cmd, video, encoder);
    cmd.args([
        "-g",
        &format!("{}", fps * 2),
        "-movflags",
        "+faststart",
    ])
    .arg(out_path);
    cmd.spawn().map_err(|e| e.to_string())
}

fn spawn_gdigrab_fallback(
    out_path: &Path,
    video: &crate::config::VideoConfig,
    encoder: &str,
    input_spec: &str,
) -> Result<Child, String> {
    let (width, height) = video.resolution.dimensions();
    let fps = video.fps.clamp(30, 120);
    let draw_mouse = if video.draw_mouse { "1" } else { "0" };
    let mut cmd = ffmpeg_cmd();
    cmd.args([
        "-y",
        "-hide_banner",
        "-loglevel",
        "error",
        "-f",
        "gdigrab",
        "-draw_mouse",
        draw_mouse,
        "-framerate",
        &fps.to_string(),
        "-i",
        input_spec,
        "-vf",
        &format!("scale={width}:{height}:force_original_aspect_ratio=decrease,pad={width}:{height}:(ow-iw)/2:(oh-ih)/2:black,format=yuv420p"),
        "-c:v",
        encoder,
    ]);
    append_encoder_rate_args(&mut cmd, video, encoder);
    cmd.args([
        "-g",
        &format!("{}", fps * 2),
        "-movflags",
        "+faststart",
    ])
    .arg(out_path);
    cmd.spawn().map_err(|e| e.to_string())
}

#[cfg(windows)]
fn spawn_wgc_recording(
    out_path: &Path,
    video: &crate::config::VideoConfig,
    encoder: &str,
    hwnd: isize,
) -> Result<(Child, crate::capture::wgc::WgcCaptureHandle), String> {
    let prep = crate::capture::wgc::prepare_window_capture(hwnd)?;
    let (width, height) = video.resolution.dimensions();
    let fps = video.fps.clamp(30, 120);
    let mut cmd = ffmpeg_cmd();
    cmd.stdin(Stdio::piped()).args([
        "-y",
        "-hide_banner",
        "-loglevel",
        "error",
        "-f",
        "rawvideo",
        "-pixel_format",
        "bgra",
        "-video_size",
        &format!("{}x{}", prep.width, prep.height),
        "-framerate",
        &fps.to_string(),
        "-i",
        "pipe:0",
        "-vf",
        &format!("scale={width}:{height}:force_original_aspect_ratio=decrease,pad={width}:{height}:(ow-iw)/2:(oh-ih)/2:black,format=yuv420p"),
        "-c:v",
        encoder,
    ]);
    append_encoder_rate_args(&mut cmd, video, encoder);
    cmd.args(["-g", &format!("{}", fps * 2), "-movflags", "+faststart"])
        .arg(out_path);
    let mut child = cmd.spawn().map_err(|e| e.to_string())?;
    let stdin = child
        .stdin
        .take()
        .ok_or_else(|| "无法获取 FFmpeg stdin".to_string())?;
    match prep.start(fps, video.draw_mouse, stdin) {
        Ok(wgc) => Ok((child, wgc)),
        Err(e) => {
            let _ = child.kill();
            Err(e)
        }
    }
}

#[cfg(not(windows))]
fn spawn_wgc_recording(
    _out_path: &Path,
    _video: &crate::config::VideoConfig,
    _encoder: &str,
    _hwnd: isize,
) -> Result<(Child, crate::capture::wgc::WgcCaptureHandle), String> {
    Err("仅支持 Windows".to_string())
}

#[cfg(windows)]
fn spawn_wgc_replay(
    seg_pattern: &Path,
    segment_secs: u32,
    video: &crate::config::VideoConfig,
    encoder: &str,
    hwnd: isize,
) -> Result<(Child, crate::capture::wgc::WgcCaptureHandle), String> {
    let prep = crate::capture::wgc::prepare_window_capture(hwnd)?;
    let (width, height) = video.resolution.dimensions();
    let fps = video.fps.clamp(30, 120);
    let mut cmd = ffmpeg_cmd();
    cmd.stdin(Stdio::piped()).args([
        "-y",
        "-hide_banner",
        "-loglevel",
        "error",
        "-f",
        "rawvideo",
        "-pixel_format",
        "bgra",
        "-video_size",
        &format!("{}x{}", prep.width, prep.height),
        "-framerate",
        &fps.to_string(),
        "-i",
        "pipe:0",
        "-vf",
        &format!("scale={width}:{height}:force_original_aspect_ratio=decrease,pad={width}:{height}:(ow-iw)/2:(oh-ih)/2:black,format=yuv420p"),
        "-c:v",
        encoder,
    ]);
    append_encoder_rate_args(&mut cmd, video, encoder);
    cmd.args([
        "-g",
        &format!("{}", fps * segment_secs),
        "-f",
        "segment",
        "-segment_time",
        &segment_secs.to_string(),
        "-reset_timestamps",
        "1",
    ])
    .arg(seg_pattern);
    let mut child = cmd.spawn().map_err(|e| e.to_string())?;
    let stdin = child
        .stdin
        .take()
        .ok_or_else(|| "无法获取 FFmpeg stdin".to_string())?;
    match prep.start(fps, video.draw_mouse, stdin) {
        Ok(wgc) => Ok((child, wgc)),
        Err(e) => {
            let _ = child.kill();
            Err(e)
        }
    }
}

#[cfg(not(windows))]
fn spawn_wgc_replay(
    _seg_pattern: &Path,
    _segment_secs: u32,
    _video: &crate::config::VideoConfig,
    _encoder: &str,
    _hwnd: isize,
) -> Result<(Child, crate::capture::wgc::WgcCaptureHandle), String> {
    Err("仅支持 Windows".to_string())
}

fn mux_video_and_embedded_audio(
    raw_video: &Path,
    sys_wav: Option<&Path>,
    mic_wav: Option<&Path>,
    out_video: &Path,
    audio_bitrate_kbps: u32,
) -> Result<(), String> {
    let ab = format!("{}k", audio_bitrate_kbps);
    let mut cmd = ffmpeg_cmd();
    cmd.args(["-y", "-hide_banner", "-loglevel", "error", "-i"])
        .arg(raw_video);

    match (sys_wav, mic_wav) {
        (Some(sys), Some(mic)) => {
            cmd.arg("-i")
                .arg(sys)
                .arg("-i")
                .arg(mic)
                .args([
                    "-filter_complex",
                    "[1:a][2:a]amix=inputs=2:duration=longest:dropout_transition=0:normalize=0[aout]",
                    "-map",
                    "0:v:0",
                    "-map",
                    "[aout]",
                    "-c:v",
                    "copy",
                    "-c:a",
                    "aac",
                    "-b:a",
                    &ab,
                ]);
        }
        (Some(one), None) | (None, Some(one)) => {
            cmd.arg("-i").arg(one).args([
                "-map",
                "0:v:0",
                "-map",
                "1:a:0",
                "-c:v",
                "copy",
                "-c:a",
                "aac",
                "-b:a",
                &ab,
            ]);
        }
        (None, None) => {
            cmd.args(["-c", "copy"]);
        }
    }

    let status = cmd
        .arg(out_video)
        .status()
        .map_err(|e| format!("封装音视频失败: {e}"))?;
    if !status.success() {
        return Err("FFmpeg 封装音视频返回错误".to_string());
    }
    Ok(())
}

/// Rolling segmented Instant Replay engine storing GOP-aligned `.ts` chunks on cache disk
/// plus rolling WASAPI system/mic audio so `save_replay()` honors audio separation identically.
pub struct ActiveReplayBuffer {
    pub session_dir: PathBuf,
    pub max_duration_secs: u32,
    pub segment_secs: u32,
    pub game_name: String,
    pub exe_name: Option<String>,
    pub effective: EffectiveSessionConfig,
    pub video_child: Child,
    pub wgc: Option<crate::capture::wgc::WgcCaptureHandle>,
    pub sys_audio_path: Option<PathBuf>,
    pub mic_audio_path: Option<PathBuf>,
    sys_audio: MutexOptionWasapi,
    mic_audio: MutexOptionWasapi,
    pub started_at: Instant,
    pub bookmarks: Vec<Bookmark>,
    cleaner_stop: Arc<AtomicBool>,
}

type MutexOptionWasapi = parking_lot::Mutex<Option<WasapiCaptureHandle>>;

impl ActiveReplayBuffer {
    pub fn start(
        cache_dir: &str,
        max_duration_secs: u32,
        game_name: String,
        exe_name: Option<String>,
        effective: EffectiveSessionConfig,
        caps: &EncoderCapabilities,
        monitor_index: usize,
        ptt_active: Arc<AtomicBool>,
        window_title: Option<String>,
        window_hwnd: Option<isize>,
    ) -> Result<Self, String> {
        let session_dir = Path::new(cache_dir).join("replay_live");
        let _ = fs::remove_dir_all(&session_dir);
        fs::create_dir_all(&session_dir).map_err(|e| format!("创建回放缓存目录失败: {e}"))?;

        let (w, h) = effective.video.resolution.dimensions();
        let fps = effective.video.fps.clamp(30, 120);
        let draw_mouse = if effective.video.draw_mouse { 1 } else { 0 };
        let encoder = pick_video_encoder(effective.video.codec, caps);
        let segment_secs = 2u32;
        let seg_pattern = session_dir.join("seg_%06d.ts");

        let mut video_child_opt = None;
        let mut wgc_handle = None;
        if effective.capture_target == crate::config::CaptureTargetKind::Window {
            if let Some(hwnd) = window_hwnd.filter(|&h| h != 0) {
                match spawn_wgc_replay(&seg_pattern, segment_secs, &effective.video, encoder, hwnd) {
                    Ok((c, wgc)) => {
                        video_child_opt = Some(c);
                        wgc_handle = Some(wgc);
                    }
                    Err(err) => {
                        tracing::warn!("WGC 即时回放启动失败，回退至 gdigrab/ddagrab: {err}");
                    }
                }
            }
            if video_child_opt.is_none() {
                if let Some(ref title) = window_title {
                    let trimmed = title.trim();
                    if !trimmed.is_empty() {
                        let mut win_cmd = ffmpeg_cmd();
                        win_cmd.args([
                            "-y",
                            "-hide_banner",
                            "-loglevel",
                            "error",
                            "-f",
                            "gdigrab",
                            "-draw_mouse",
                            &draw_mouse.to_string(),
                            "-framerate",
                            &fps.to_string(),
                            "-i",
                            &format!("title={trimmed}"),
                            "-vf",
                            &format!("scale={w}:{h}:force_original_aspect_ratio=decrease,pad={w}:{h}:(ow-iw)/2:(oh-ih)/2:black,format=yuv420p"),
                            "-c:v",
                            encoder,
                        ]);
                        append_encoder_rate_args(&mut win_cmd, &effective.video, encoder);
                        win_cmd
                            .args([
                                "-g",
                                &format!("{}", fps * segment_secs),
                                "-f",
                                "segment",
                                "-segment_time",
                                &segment_secs.to_string(),
                                "-reset_timestamps",
                                "1",
                            ])
                            .arg(&seg_pattern);
                        if let Ok(mut c) = win_cmd.spawn() {
                            std::thread::sleep(Duration::from_millis(120));
                            if matches!(c.try_wait(), Ok(None)) {
                                video_child_opt = Some(c);
                            } else {
                                let _ = c.kill();
                            }
                        }
                    }
                }
            }
        }

        let video_child = match video_child_opt {
            Some(c) => c,
            None => {
                let filter = format!(
                    "ddagrab=output_idx={monitor_index}:framerate={fps}:draw_mouse={draw_mouse},hwdownload,format=bgra,scale={width}:{height}:flags=fast_bilinear,format=yuv420p",
                    width = w,
                    height = h
                );

                let mut cmd = ffmpeg_cmd();
                cmd.args([
                    "-y",
                    "-hide_banner",
                    "-loglevel",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    &filter,
                    "-c:v",
                    encoder,
                ]);
                append_encoder_rate_args(&mut cmd, &effective.video, encoder);
                cmd.args([
                    "-g",
                    &format!("{}", fps * segment_secs),
                    "-f",
                    "segment",
                    "-segment_time",
                    &segment_secs.to_string(),
                    "-reset_timestamps",
                    "1",
                ])
                .arg(&seg_pattern);

                cmd.spawn().map_err(|e| format!("启动即时回放失败: {e}"))?
            }
        };

        let want_sys = effective.audio.game.is_enabled() || effective.audio.system.is_enabled();
        let want_mic = effective.audio.mic.is_enabled() && effective.audio.mic_mode != MicMode::Muted;
        let mic_ptt = if effective.audio.mic_mode == MicMode::PushToTalk {
            Some(ptt_active)
        } else {
            None
        };

        let (sys_audio_path, sys_audio) = if want_sys {
            let wav = session_dir.join("replay_game.wav");
            match start_wasapi_capture(
                WasapiSource::SystemLoopback,
                effective.audio.output_device_id.clone(),
                wav.clone(),
                None,
                effective.audio.game_gain_pct,
                None,
            ) {
                Ok(h) => (Some(wav), Some(h)),
                Err(err) => {
                    tracing::warn!("回放系统音频捕获启动失败: {err}");
                    (None, None)
                }
            }
        } else {
            (None, None)
        };

        let (mic_audio_path, mic_audio) = if want_mic {
            let wav = session_dir.join("replay_mic.wav");
            match start_wasapi_capture(
                WasapiSource::Microphone,
                effective.audio.input_device_id.clone(),
                wav.clone(),
                None,
                effective.audio.mic_gain_pct,
                mic_ptt,
            ) {
                Ok(h) => (Some(wav), Some(h)),
                Err(err) => {
                    tracing::warn!("回放麦克风捕获启动失败: {err}");
                    (None, None)
                }
            }
        } else {
            (None, None)
        };

        // Background cleaner keeps only max_duration_secs worth of segments.
        let cleaner_stop = Arc::new(AtomicBool::new(false));
        let stop_clone = Arc::clone(&cleaner_stop);
        let dir_clone = session_dir.clone();
        let max_keep = (max_duration_secs / segment_secs).max(4) as usize + 2;
        std::thread::Builder::new()
            .name("replay-cleaner".into())
            .spawn(move || {
                while !stop_clone.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_secs(2));
                    let mut segs = list_ts_segments(&dir_clone);
                    if segs.len() > max_keep {
                        let remove_count = segs.len() - max_keep;
                        for old in segs.drain(..remove_count) {
                            let _ = fs::remove_file(old);
                        }
                    }
                }
            })
            .ok();

        Ok(Self {
            session_dir,
            max_duration_secs,
            segment_secs,
            game_name,
            exe_name,
            effective,
            video_child,
            wgc: wgc_handle,
            sys_audio_path,
            mic_audio_path,
            sys_audio: parking_lot::Mutex::new(sys_audio),
            mic_audio: parking_lot::Mutex::new(mic_audio),
            started_at: Instant::now(),
            bookmarks: Vec::new(),
            cleaner_stop,
        })
    }

    pub fn buffered_seconds(&self) -> u64 {
        (list_ts_segments(&self.session_dir).len() as u64) * (self.segment_secs as u64)
    }

    pub fn buffered_bytes(&self) -> u64 {
        list_ts_segments(&self.session_dir)
            .iter()
            .filter_map(|p| fs::metadata(p).ok())
            .map(|m| m.len())
            .sum()
    }

    pub fn audio_levels(&self) -> (f32, f32) {
        let sys = self
            .sys_audio
            .lock()
            .as_ref()
            .map(|h| f32::from_bits(h.level_bits.load(Ordering::Relaxed)))
            .unwrap_or(0.0);
        let mic = self
            .mic_audio
            .lock()
            .as_ref()
            .map(|h| f32::from_bits(h.level_bits.load(Ordering::Relaxed)))
            .unwrap_or(0.0);
        (sys, mic)
    }

    pub fn add_bookmark(&mut self, label: Option<String>) -> Bookmark {
        let elapsed_ms = self.started_at.elapsed().as_millis() as u64;
        let bm = Bookmark {
            id: Uuid::new_v4().to_string(),
            label: label
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| format!("高光标记 {}", Local::now().format("%H:%M:%S"))),
            timestamp_ms: elapsed_ms,
            created_at_iso: Local::now().to_rfc3339(),
        };
        self.bookmarks.push(bm.clone());
        bm
    }

    pub fn clone_save_context(&self) -> ReplaySaveContext {
        ReplaySaveContext {
            session_dir: self.session_dir.clone(),
            segment_secs: self.segment_secs,
            game_name: self.game_name.clone(),
            exe_name: self.exe_name.clone(),
            effective: self.effective.clone(),
            sys_audio_path: self.sys_audio_path.clone(),
            mic_audio_path: self.mic_audio_path.clone(),
            bookmarks: self.bookmarks.clone(),
        }
    }

    /// Atomically snapshot the latest segments (or trailing `last_seconds`) and stream-copy
    /// into a playable MP4/MKV clip bundle!
    pub fn save_replay(
        &self,
        output_dir: &str,
        naming_template: &str,
        last_seconds: Option<u32>,
    ) -> Result<ClipMetadata, String> {
        self.clone_save_context()
            .save_replay(output_dir, naming_template, last_seconds)
    }

    pub fn stop(mut self) {
        self.cleaner_stop.store(true, Ordering::SeqCst);
        if let Some(h) = self.sys_audio.lock().take() {
            let _ = h.stop();
        }
        if let Some(h) = self.mic_audio.lock().take() {
            let _ = h.stop();
        }
        if let Some(wgc) = self.wgc.take() {
            wgc.stop();
        }
        graceful_stop_ffmpeg(self.video_child);
        let _ = fs::remove_dir_all(&self.session_dir);
    }
}

#[derive(Clone)]
pub struct ReplaySaveContext {
    pub session_dir: PathBuf,
    pub segment_secs: u32,
    pub game_name: String,
    pub exe_name: Option<String>,
    pub effective: EffectiveSessionConfig,
    pub sys_audio_path: Option<PathBuf>,
    pub mic_audio_path: Option<PathBuf>,
    pub bookmarks: Vec<Bookmark>,
}

impl ReplaySaveContext {
    pub fn save_replay(
        &self,
        output_dir: &str,
        naming_template: &str,
        last_seconds: Option<u32>,
    ) -> Result<ClipMetadata, String> {
        let mut segs = list_ts_segments(&self.session_dir);
        // Drop the very last segment if still being actively written.
        if segs.len() > 1 {
            segs.pop();
        }
        if segs.is_empty() {
            return Err("当前回放缓冲区尚无完整分片，请等待 2~4 秒后再保存".to_string());
        }
        if let Some(secs) = last_seconds {
            let keep = (secs / self.segment_secs).max(1) as usize;
            if segs.len() > keep {
                let start = segs.len() - keep;
                segs = segs.split_off(start);
            }
        }

        let (w, h) = self.effective.video.resolution.dimensions();
        let folder_name =
            render_naming_template(naming_template, &self.game_name, w, h, self.effective.video.fps);
        let clip_dir = allocate_clip_directory_named(output_dir, &self.game_name, &folder_name)?;
        let concat_list = clip_dir.join("concat.txt");
        let mut list_file =
            File::create(&concat_list).map_err(|e| format!("创建拼接清单失败: {e}"))?;
        for seg in &segs {
            let escaped = seg.to_string_lossy().replace('\'', "'\\''");
            writeln!(list_file, "file '{escaped}'").map_err(|e| e.to_string())?;
        }
        drop(list_file);

        let ext = container_ext(self.effective.video.container);
        let raw_video = clip_dir.join(format!("clip_raw.{ext}"));
        let final_video = clip_dir.join(format!("clip.{ext}"));
        let mut cmd = ffmpeg_cmd();
        cmd.args([
            "-y",
            "-hide_banner",
            "-loglevel",
            "error",
            "-f",
            "concat",
            "-safe",
            "0",
            "-i",
        ])
        .arg(&concat_list)
        .args(["-c", "copy", "-movflags", "+faststart"])
        .arg(&raw_video);
        let status = cmd.status().map_err(|e| format!("导出即时回放失败: {e}"))?;
        let _ = fs::remove_file(&concat_list);
        if !status.success() {
            return Err("FFmpeg 拼接导出回放失败".to_string());
        }

        let fallback_ms = (segs.len() as u64) * (self.segment_secs as u64) * 1000;
        let duration_ms = probe_duration_ms(&raw_video, fallback_ms);
        let first_seg_idx = segs
            .first()
            .and_then(|p| p.file_stem()?.to_str()?.strip_prefix("seg_")?.parse::<u64>().ok())
            .unwrap_or(0);
        let audio_start_secs = (first_seg_idx * (self.segment_secs as u64)) as f64;
        let audio_dur_secs = (duration_ms as f64 / 1000.0).max(1.0);

        // Slice the exact time window [audio_start_secs, +audio_dur_secs] matching the kept video segments.
        let slice_audio = |src: Option<&PathBuf>, out_name: &str| -> Option<PathBuf> {
            let src_path = src?;
            if !src_path.is_file() || fs::metadata(src_path).map(|m| m.len()).unwrap_or(0) <= 44 {
                return None;
            }
            let out_wav = clip_dir.join(out_name);
            let mut sc = ffmpeg_cmd();
            sc.args([
                "-y",
                "-hide_banner",
                "-loglevel",
                "error",
                "-ss",
                &format!("{audio_start_secs:.3}"),
                "-t",
                &format!("{audio_dur_secs:.3}"),
                "-i",
            ])
            .arg(src_path)
            .args(["-c:a", "pcm_s16le"])
            .arg(&out_wav);
            if sc.status().map(|s| s.success()).unwrap_or(false) && out_wav.is_file() {
                Some(out_wav)
            } else {
                None
            }
        };

        let (sys_wav, mic_wav) = std::thread::scope(|s| {
            let h_sys = s.spawn(|| slice_audio(self.sys_audio_path.as_ref(), "clip_game.wav"));
            let h_mic = s.spawn(|| slice_audio(self.mic_audio_path.as_ref(), "clip_mic.wav"));
            (
                h_sys.join().ok().flatten(),
                h_mic.join().ok().flatten(),
            )
        });
        let routing = &self.effective.audio;

        let embed_sys = (routing.game.embeds_in_video() || routing.system.embeds_in_video())
            && sys_wav.is_some();
        let embed_mic = routing.mic.embeds_in_video() && mic_wav.is_some();

        if !embed_sys && !embed_mic {
            fs::rename(&raw_video, &final_video)
                .map_err(|e| format!("移动回放视频失败: {e}"))?;
        } else {
            mux_video_and_embedded_audio(
                &raw_video,
                sys_wav.as_deref().filter(|_| embed_sys),
                mic_wav.as_deref().filter(|_| embed_mic),
                &final_video,
                routing.audio_bitrate_kbps,
            )?;
            let _ = fs::remove_file(&raw_video);
        }

        let mut separate_audio_tracks = Vec::new();
        let want_sep_sys = routing.game.writes_separate() || routing.system.writes_separate();
        if let Some(ref wav) = sys_wav {
            if want_sep_sys {
                let source_name = if routing.game.writes_separate() {
                    "game"
                } else {
                    "system"
                };
                let out_path = transcode_wav_if_needed(
                    wav,
                    routing.separate_format,
                    routing.audio_bitrate_kbps,
                )?;
                separate_audio_tracks.push(AudioTrackFile {
                    source: source_name.to_string(),
                    path: out_path.to_string_lossy().to_string(),
                    format: out_path
                        .extension()
                        .and_then(|e| e.to_str())
                        .unwrap_or("wav")
                        .to_string(),
                    embedded_in_video: embed_sys,
                });
            } else {
                let _ = fs::remove_file(wav);
            }
        }
        if let Some(ref wav) = mic_wav {
            if routing.mic.writes_separate() {
                let out_path = transcode_wav_if_needed(
                    wav,
                    routing.separate_format,
                    routing.audio_bitrate_kbps,
                )?;
                separate_audio_tracks.push(AudioTrackFile {
                    source: "mic".to_string(),
                    path: out_path.to_string_lossy().to_string(),
                    format: out_path
                        .extension()
                        .and_then(|e| e.to_str())
                        .unwrap_or("wav")
                        .to_string(),
                    embedded_in_video: embed_mic,
                });
            } else {
                let _ = fs::remove_file(wav);
            }
        }

        let thumb_path_buf = clip_dir.join("clip_thumb.jpg");
        let thumb_path = if extract_thumbnail(&final_video, &thumb_path_buf) {
            Some(thumb_path_buf.to_string_lossy().to_string())
        } else {
            None
        };

        let bookmarks_path = if !self.bookmarks.is_empty() {
            let bp = clip_dir.join("clip_bookmarks.json");
            let _ = write_clip_bookmarks(&bp, &self.bookmarks);
            Some(bp.to_string_lossy().to_string())
        } else {
            None
        };

        let size_bytes = fs::metadata(&final_video).map(|m| m.len()).unwrap_or(0);
        let (cfg_embedded, cfg_has_mic, cfg_mic_emb) = build_audio_track_flags(routing);
        let (w, h) = self.effective.video.resolution.dimensions();

        let meta = ClipMetadata {
            id: Uuid::new_v4().to_string(),
            game_name: self.game_name.clone(),
            exe_name: self.exe_name.clone(),
            created_at_iso: Local::now().to_rfc3339(),
            duration_ms,
            container: self.effective.video.container,
            codec: self.effective.video.codec,
            width: w,
            height: h,
            fps: self.effective.video.fps,
            video_path: final_video.to_string_lossy().to_string(),
            thumb_path,
            bookmarks_path,
            bookmark_count: self.bookmarks.len(),
            has_embedded_audio: cfg_embedded && (embed_sys || embed_mic),
            has_mic_track: cfg_has_mic && mic_wav.is_some(),
            mic_embedded: cfg_mic_emb && embed_mic,
            separate_audio_tracks,
            profile_name: self.effective.profile_name.clone(),
            size_bytes,
            title: None,
            tags: Vec::new(),
            favorite: false,
        };

        write_clip_meta(&clip_dir.join("clip_meta.json"), &meta)?;
        Ok(meta)
    }
}

fn list_ts_segments(dir: &Path) -> Vec<PathBuf> {
    let Ok(rd) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("ts"))
        .collect();
    files.sort();
    files
}

/// Losslessly trim a clip bundle (`-c copy`) along with every separated sidecar audio file
/// and shift bookmarks inside `[start_ms, end_ms]`.
pub fn trim_clip_bundle(
    output_dir: &str,
    clip_id: &str,
    start_ms: u64,
    end_ms: u64,
) -> Result<ClipMetadata, String> {
    if end_ms <= start_ms + 500 {
        return Err("结束时间必须比开始时间晚至少 0.5 秒".to_string());
    }
    let clips = crate::library::scan_clips(output_dir);
    let Some(src) = clips.into_iter().find(|c| c.id == clip_id) else {
        return Err("未找到要裁剪的录像".to_string());
    };

    let start_s = start_ms as f64 / 1000.0;
    let end_s = end_ms as f64 / 1000.0;
    let clip_dir = allocate_clip_directory(output_dir, &src.game_name)?;
    let ext = container_ext(src.container);
    let out_video = clip_dir.join(format!("clip.{ext}"));

    let mut cmd = ffmpeg_cmd();
    cmd.args([
        "-y",
        "-hide_banner",
        "-loglevel",
        "error",
        "-ss",
        &format!("{start_s:.3}"),
        "-to",
        &format!("{end_s:.3}"),
        "-i",
    ])
    .arg(&src.video_path)
    .args(["-c", "copy", "-movflags", "+faststart"])
    .arg(&out_video);
    let status = cmd.status().map_err(|e| format!("裁剪视频失败: {e}"))?;
    if !status.success() {
        return Err("FFmpeg 无损裁剪失败".to_string());
    }

    let mut trimmed_tracks = Vec::new();
    for track in &src.separate_audio_tracks {
        let src_audio = Path::new(&track.path);
        if !src_audio.is_file() {
            continue;
        }
        let out_audio = clip_dir.join(format!("clip_{}.{}", track.source, track.format));
        let mut ac = ffmpeg_cmd();
        ac.args([
            "-y",
            "-hide_banner",
            "-loglevel",
            "error",
            "-ss",
            &format!("{start_s:.3}"),
            "-to",
            &format!("{end_s:.3}"),
            "-i",
        ])
        .arg(src_audio)
        .args(["-c", "copy"])
        .arg(&out_audio);
        if ac.status().map(|s| s.success()).unwrap_or(false) && out_audio.is_file() {
            trimmed_tracks.push(AudioTrackFile {
                source: track.source.clone(),
                path: out_audio.to_string_lossy().to_string(),
                format: track.format.clone(),
                embedded_in_video: track.embedded_in_video,
            });
        }
    }

    let src_bms = crate::library::load_clip_bookmarks(&src);
    let shifted_bms: Vec<Bookmark> = src_bms
        .into_iter()
        .filter(|b| b.timestamp_ms >= start_ms && b.timestamp_ms <= end_ms)
        .map(|b| Bookmark {
            id: Uuid::new_v4().to_string(),
            label: b.label,
            timestamp_ms: b.timestamp_ms.saturating_sub(start_ms),
            created_at_iso: b.created_at_iso,
        })
        .collect();
    let bookmarks_path = if !shifted_bms.is_empty() {
        let bp = clip_dir.join("clip_bookmarks.json");
        let _ = write_clip_bookmarks(&bp, &shifted_bms);
        Some(bp.to_string_lossy().to_string())
    } else {
        None
    };

    let thumb_path_buf = clip_dir.join("clip_thumb.jpg");
    let thumb_path = if extract_thumbnail(&out_video, &thumb_path_buf) {
        Some(thumb_path_buf.to_string_lossy().to_string())
    } else {
        None
    };

    let duration_ms = probe_duration_ms(&out_video, end_ms.saturating_sub(start_ms));
    let size_bytes = fs::metadata(&out_video).map(|m| m.len()).unwrap_or(0);

    let meta = ClipMetadata {
        id: Uuid::new_v4().to_string(),
        game_name: src.game_name,
        exe_name: src.exe_name,
        created_at_iso: Local::now().to_rfc3339(),
        duration_ms,
        container: src.container,
        codec: src.codec,
        width: src.width,
        height: src.height,
        fps: src.fps,
        video_path: out_video.to_string_lossy().to_string(),
        thumb_path,
        bookmarks_path,
        bookmark_count: shifted_bms.len(),
        has_embedded_audio: src.has_embedded_audio,
        has_mic_track: src.has_mic_track,
        mic_embedded: src.mic_embedded,
        separate_audio_tracks: trimmed_tracks,
        profile_name: format!("{} (裁剪)", src.profile_name),
        size_bytes,
        title: src.title.map(|t| format!("{t} (裁剪)")),
        tags: src.tags,
        favorite: false,
    };

    write_clip_meta(&clip_dir.join("clip_meta.json"), &meta)?;
    Ok(meta)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capture::encoder::probe_encoder_capabilities;
    use crate::config::{
        AudioRouteMode, AudioRoutingConfig, CaptureTargetKind, GameRuleAction,
        ResolutionPreset, SeparateAudioFormat, VideoConfig,
    };

    #[test]
    fn encoder_selection_prefers_nvenc_when_available() {
        let caps = EncoderCapabilities {
            h264: true,
            hevc: true,
            av1: false,
            preferred_backend: "NVENC (NVIDIA Hardware)".into(),
            adapters: Vec::new(),
        };
        assert_eq!(pick_video_encoder(VideoCodec::H264, &caps), "h264_nvenc");
        assert_eq!(pick_video_encoder(VideoCodec::Hevc, &caps), "hevc_nvenc");
        // Falls back cleanly when AV1 is unsupported
        assert_eq!(pick_video_encoder(VideoCodec::Av1, &caps), "h264_nvenc");
    }

    #[test]
    #[cfg(windows)]
    fn end_to_end_silent_video_recording_and_replay_bundle() {
        let tmp = tempfile::tempdir().unwrap();
        let caps = probe_encoder_capabilities();
        let eff = EffectiveSessionConfig {
            profile_name: "无声视频 + 独立音频".into(),
            matched_rule_id: None,
            action: GameRuleAction::Record,
            capture_target: CaptureTargetKind::Monitor,
            video: VideoConfig {
                container: VideoContainer::Mp4,
                codec: VideoCodec::H264,
                resolution: ResolutionPreset::P720,
                fps: 30,
                bitrate_kbps: 4_000,
                target_monitor_id: "primary".into(),
                ..Default::default()
            },
            audio: AudioRoutingConfig {
                game: AudioRouteMode::Separate,
                system: AudioRouteMode::Off,
                mic: AudioRouteMode::Off,
                separate_format: SeparateAudioFormat::Wav,
                ..Default::default()
            },
        };

        let mut rec = ActiveRecording::start(
            tmp.path().to_str().unwrap(),
            "{game}_{date}_{time}",
            "桌面测试".into(),
            None,
            eff,
            &caps,
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicBool::new(false)),
            0,
            None,
            None,
        )
        .expect("start recording");

        std::thread::sleep(Duration::from_millis(2200));
        rec.add_bookmark(Some("测试书签".into()));
        let meta = rec.stop().expect("stop recording");

        assert!(Path::new(&meta.video_path).is_file());
        assert!(meta.size_bytes > 1000, "video must be non-empty");
        assert!(!meta.has_embedded_audio, "video must have no embedded audio");
        assert_eq!(meta.bookmark_count, 1);
        assert!(meta.bookmarks_path.is_some());
        assert!(meta.thumb_path.as_deref().map(|p| Path::new(p).is_file()).unwrap_or(false));
    }

    #[test]
    #[cfg(windows)]
    fn end_to_end_embedded_audio_recording_contains_real_audio_stream() {
        let tmp = tempfile::tempdir().unwrap();
        let caps = probe_encoder_capabilities();
        let eff = EffectiveSessionConfig {
            profile_name: "全音轨正常录制".into(),
            matched_rule_id: None,
            action: GameRuleAction::Record,
            capture_target: CaptureTargetKind::Monitor,
            video: VideoConfig {
                container: VideoContainer::Mp4,
                codec: VideoCodec::H264,
                resolution: ResolutionPreset::P720,
                fps: 30,
                bitrate_kbps: 4_000,
                target_monitor_id: "primary".into(),
                ..Default::default()
            },
            audio: AudioRoutingConfig {
                game: AudioRouteMode::Embed,
                system: AudioRouteMode::Embed,
                mic: AudioRouteMode::Embed,
                separate_format: SeparateAudioFormat::Aac,
                ..Default::default()
            },
        };

        let rec = ActiveRecording::start(
            tmp.path().to_str().unwrap(),
            "{game}_{date}_{time}",
            "音频测试".into(),
            None,
            eff,
            &caps,
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicBool::new(false)),
            0,
            None,
            None,
        )
        .expect("start recording");

        std::thread::sleep(Duration::from_millis(2200));
        let meta = rec.stop().expect("stop recording");
        assert!(meta.has_embedded_audio, "must mark embedded audio true");

        // Verify with ffprobe that the output MP4 ACTUALLY contains an audio stream!
        let probe = Command::new("ffprobe")
            .args([
                "-v",
                "error",
                "-select_streams",
                "a",
                "-show_entries",
                "stream=codec_name",
                "-of",
                "default=noprint_wrappers=1:nokey=1",
            ])
            .arg(&meta.video_path)
            .output()
            .expect("ffprobe");
        let audio_codecs = String::from_utf8_lossy(&probe.stdout);
        assert!(
            !audio_codecs.trim().is_empty(),
            "expected real embedded audio stream in MP4, got empty (stderr={})",
            String::from_utf8_lossy(&probe.stderr)
        );
    }
}
