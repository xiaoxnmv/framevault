use crate::capture::ring_buffer::Bookmark;
use crate::config::{AudioRoutingConfig, VideoCodec, VideoContainer};
use chrono::Local;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioTrackFile {
    /// "game" | "system" | "mic"
    pub source: String,
    pub path: String,
    pub format: String,
    pub embedded_in_video: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClipMetadata {
    pub id: String,
    pub game_name: String,
    pub exe_name: Option<String>,
    pub created_at_iso: String,
    pub duration_ms: u64,
    pub container: VideoContainer,
    pub codec: VideoCodec,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub video_path: String,
    pub thumb_path: Option<String>,
    pub bookmarks_path: Option<String>,
    pub bookmark_count: usize,
    pub has_embedded_audio: bool,
    pub has_mic_track: bool,
    pub mic_embedded: bool,
    pub separate_audio_tracks: Vec<AudioTrackFile>,
    pub profile_name: String,
    pub size_bytes: u64,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub favorite: bool,
}

pub fn sanitize_folder_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| match c {
            '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            _ => c,
        })
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        "桌面".to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn render_naming_template(
    template: &str,
    game_name: &str,
    width: u32,
    height: u32,
    fps: u32,
) -> String {
    let now = Local::now();
    let safe_game = sanitize_folder_name(game_name);
    let rendered = template
        .replace("{game}", &safe_game)
        .replace("{date}", &now.format("%Y-%m-%d").to_string())
        .replace("{time}", &now.format("%H-%M-%S").to_string())
        .replace("{res}", &format!("{width}x{height}"))
        .replace("{fps}", &format!("{fps}fps"));
    sanitize_folder_name(&rendered)
}

pub fn allocate_clip_directory_named(
    output_dir: &str,
    game_name: &str,
    folder_name: &str,
) -> Result<PathBuf, String> {
    let safe_name = sanitize_folder_name(folder_name);
    let parent = Path::new(output_dir).join(sanitize_folder_name(game_name));
    let mut folder = parent.join(&safe_name);
    let mut seq = 2u32;
    while folder.exists() {
        folder = parent.join(format!("{safe_name}_{seq}"));
        seq += 1;
    }
    fs::create_dir_all(&folder).map_err(|e| format!("创建录像目录失败: {e}"))?;
    Ok(folder)
}

pub fn allocate_clip_directory(output_dir: &str, game_name: &str) -> Result<PathBuf, String> {
    let base_stamp = Local::now().format("%Y-%m-%d_%H-%M-%S").to_string();
    allocate_clip_directory_named(output_dir, game_name, &base_stamp)
}

/// Write raw 16-bit PCM mono/stereo samples as a standard RIFF WAVE file.
pub fn write_pcm_wav(
    path: &Path,
    sample_rate: u32,
    channels: u16,
    bits_per_sample: u16,
    pcm_data: &[u8],
) -> Result<(), String> {
    let byte_rate = sample_rate * (channels as u32) * (bits_per_sample as u32 / 8);
    let block_align = channels * (bits_per_sample / 8);
    let data_len = pcm_data.len() as u32;
    let riff_size = 36u32.saturating_add(data_len);

    let mut file = File::create(path).map_err(|e| format!("创建 WAV 文件失败: {e}"))?;
    file.write_all(b"RIFF").map_err(|e| e.to_string())?;
    file.write_all(&riff_size.to_le_bytes()).map_err(|e| e.to_string())?;
    file.write_all(b"WAVE").map_err(|e| e.to_string())?;
    file.write_all(b"fmt ").map_err(|e| e.to_string())?;
    file.write_all(&16u32.to_le_bytes()).map_err(|e| e.to_string())?;
    file.write_all(&1u16.to_le_bytes()).map_err(|e| e.to_string())?; // PCM
    file.write_all(&channels.to_le_bytes()).map_err(|e| e.to_string())?;
    file.write_all(&sample_rate.to_le_bytes()).map_err(|e| e.to_string())?;
    file.write_all(&byte_rate.to_le_bytes()).map_err(|e| e.to_string())?;
    file.write_all(&block_align.to_le_bytes()).map_err(|e| e.to_string())?;
    file.write_all(&bits_per_sample.to_le_bytes()).map_err(|e| e.to_string())?;
    file.write_all(b"data").map_err(|e| e.to_string())?;
    file.write_all(&data_len.to_le_bytes()).map_err(|e| e.to_string())?;
    file.write_all(pcm_data).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn write_clip_bookmarks(path: &Path, bookmarks: &[Bookmark]) -> Result<(), String> {
    let raw = serde_json::to_string_pretty(bookmarks).map_err(|e| e.to_string())?;
    fs::write(path, raw).map_err(|e| format!("写入书签文件失败: {e}"))
}

pub fn write_clip_meta(path: &Path, meta: &ClipMetadata) -> Result<(), String> {
    let raw = serde_json::to_string_pretty(meta).map_err(|e| e.to_string())?;
    fs::write(path, raw).map_err(|e| format!("写入元数据失败: {e}"))
}

pub fn build_audio_track_flags(routing: &AudioRoutingConfig) -> (bool, bool, bool) {
    let has_embedded_audio = routing.game.embeds_in_video()
        || routing.system.embeds_in_video()
        || routing.mic.embeds_in_video();
    let has_mic_track = routing.mic.is_enabled();
    let mic_embedded = routing.mic.embeds_in_video();
    (has_embedded_audio, has_mic_track, mic_embedded)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{AudioRouteMode, SeparateAudioFormat};

    #[test]
    fn wav_writer_produces_valid_riff_header() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("test_game.wav");
        let pcm = vec![0u8; 4800];
        write_pcm_wav(&path, 48_000, 2, 16, &pcm).unwrap();
        let bytes = fs::read(&path).unwrap();
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(&bytes[8..12], b"WAVE");
        assert_eq!(&bytes[36..40], b"data");
        assert_eq!(bytes.len(), 44 + pcm.len());
    }

    #[test]
    fn audio_track_flags_reflect_silent_video_with_separate_mic() {
        let routing = AudioRoutingConfig {
            game: AudioRouteMode::Separate,
            system: AudioRouteMode::Off,
            mic: AudioRouteMode::Separate,
            separate_format: SeparateAudioFormat::Wav,
            ..Default::default()
        };
        let (embedded, has_mic, mic_emb) = build_audio_track_flags(&routing);
        assert!(!embedded);
        assert!(has_mic);
        assert!(!mic_emb);
    }

    #[test]
    fn sanitize_folder_name_removes_illegal_chars() {
        assert_eq!(sanitize_folder_name("Game: Test/1*"), "Game_ Test_1_");
        assert_eq!(sanitize_folder_name("   "), "桌面");
    }

    #[test]
    fn render_naming_template_replaces_tokens_and_sanitizes() {
        let out = render_naming_template("{game}_{res}_{fps}", "Valorant:Test", 1920, 1080, 60);
        assert_eq!(out, "Valorant_Test_1920x1080_60fps");
    }
}
