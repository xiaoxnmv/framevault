use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeId {
    WarmAmber,
    DarkroomBlue,
    ShadowplayGreen,
    MonoContrast,
}

impl Default for ThemeId {
    fn default() -> Self {
        Self::WarmAmber
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiDensity {
    Comfortable,
    Compact,
}

impl Default for UiDensity {
    fn default() -> Self {
        Self::Comfortable
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CornerStyle {
    Sharp,
    Soft,
}

impl Default for CornerStyle {
    fn default() -> Self {
        Self::Sharp
    }
}

fn default_font_scale_pct() -> u32 {
    100
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppearanceConfig {
    #[serde(default)]
    pub theme: ThemeId,
    #[serde(default)]
    pub custom_accent_hex: Option<String>,
    #[serde(default)]
    pub density: UiDensity,
    #[serde(default)]
    pub corners: CornerStyle,
    #[serde(default = "default_font_scale_pct")]
    pub font_scale_pct: u32,
}

impl Default for AppearanceConfig {
    fn default() -> Self {
        Self {
            theme: ThemeId::WarmAmber,
            custom_accent_hex: None,
            density: UiDensity::Comfortable,
            corners: CornerStyle::Sharp,
            font_scale_pct: 100,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RateControlMode {
    Cbr,
    Vbr,
    Cqp,
}

impl Default for RateControlMode {
    fn default() -> Self {
        Self::Vbr
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EncoderPreset {
    Fast,
    Balanced,
    Quality,
}

impl Default for EncoderPreset {
    fn default() -> Self {
        Self::Balanced
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MicMode {
    AlwaysOn,
    Muted,
    PushToTalk,
}

impl Default for MicMode {
    fn default() -> Self {
        Self::AlwaysOn
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScreenshotFormat {
    Png,
    Jpg,
}

impl Default for ScreenshotFormat {
    fn default() -> Self {
        Self::Png
    }
}

fn default_jpg_quality() -> u8 {
    92
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScreenshotMode {
    SaveAndCopy,
    ClipboardOnly,
    SaveOnly,
}

impl Default for ScreenshotMode {
    fn default() -> Self {
        Self::SaveAndCopy
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScreenshotConfig {
    #[serde(default)]
    pub mode: ScreenshotMode,
    #[serde(default)]
    pub format: ScreenshotFormat,
    #[serde(default = "default_jpg_quality")]
    pub jpg_quality: u8,
    #[serde(default = "default_true")]
    pub copy_to_clipboard: bool,
}

impl Default for ScreenshotConfig {
    fn default() -> Self {
        Self {
            mode: ScreenshotMode::SaveAndCopy,
            format: ScreenshotFormat::Png,
            jpg_quality: 92,
            copy_to_clipboard: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeedbackConfig {
    #[serde(default = "default_true")]
    pub sound_enabled: bool,
    #[serde(default = "default_true")]
    pub notify_on_save: bool,
}

impl Default for FeedbackConfig {
    fn default() -> Self {
        Self {
            sound_enabled: true,
            notify_on_save: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VideoContainer {
    Mp4,
    Mkv,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VideoCodec {
    H264,
    Hevc,
    Av1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResolutionPreset {
    P720,
    P1080,
    P1440,
    P2160,
}

impl ResolutionPreset {
    pub fn dimensions(self) -> (u32, u32) {
        match self {
            Self::P720 => (1280, 720),
            Self::P1080 => (1920, 1080),
            Self::P1440 => (2560, 1440),
            Self::P2160 => (3840, 2160),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioRouteMode {
    Off,
    Embed,
    Separate,
    Both,
}

impl AudioRouteMode {
    pub fn is_enabled(self) -> bool {
        !matches!(self, Self::Off)
    }

    pub fn writes_separate(self) -> bool {
        matches!(self, Self::Separate | Self::Both)
    }

    pub fn embeds_in_video(self) -> bool {
        matches!(self, Self::Embed | Self::Both)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SeparateAudioFormat {
    Aac,
    Wav,
    Flac,
}

impl SeparateAudioFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Aac => "aac",
            Self::Wav => "wav",
            Self::Flac => "flac",
        }
    }
}

fn default_gain_pct() -> u32 {
    100
}

fn default_audio_bitrate() -> u32 {
    192
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioRoutingConfig {
    pub game: AudioRouteMode,
    pub system: AudioRouteMode,
    pub mic: AudioRouteMode,
    pub separate_format: SeparateAudioFormat,
    #[serde(default)]
    pub output_device_id: Option<String>,
    #[serde(default)]
    pub input_device_id: Option<String>,
    #[serde(default)]
    pub mic_mode: MicMode,
    #[serde(default = "default_gain_pct")]
    pub game_gain_pct: u32,
    #[serde(default = "default_gain_pct")]
    pub mic_gain_pct: u32,
    #[serde(default = "default_audio_bitrate")]
    pub audio_bitrate_kbps: u32,
}

impl Default for AudioRoutingConfig {
    fn default() -> Self {
        Self {
            game: AudioRouteMode::Separate,
            system: AudioRouteMode::Off,
            mic: AudioRouteMode::Separate,
            separate_format: SeparateAudioFormat::Wav,
            output_device_id: None,
            input_device_id: None,
            mic_mode: MicMode::AlwaysOn,
            game_gain_pct: 100,
            mic_gain_pct: 100,
            audio_bitrate_kbps: 192,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioPreset {
    pub id: String,
    pub name: String,
    pub description: String,
    pub routing: AudioRoutingConfig,
}

pub fn default_audio_presets() -> Vec<AudioPreset> {
    vec![
        AudioPreset {
            id: "silent_video_separate".to_string(),
            name: "无声视频 + 独立音频".to_string(),
            description: "视频纯画面无音轨，游戏音与麦克风单独输出同名音频文件，剪辑友好".to_string(),
            routing: AudioRoutingConfig {
                game: AudioRouteMode::Separate,
                system: AudioRouteMode::Off,
                mic: AudioRouteMode::Separate,
                separate_format: SeparateAudioFormat::Wav,
                output_device_id: None,
                input_device_id: None,
                mic_mode: MicMode::AlwaysOn,
                game_gain_pct: 100,
                mic_gain_pct: 100,
                audio_bitrate_kbps: 192,
            },
        },
        AudioPreset {
            id: "game_only_no_mic".to_string(),
            name: "仅游戏音（关麦）".to_string(),
            description: "只录制游戏进程内声音并内嵌进视频，不录制麦克风".to_string(),
            routing: AudioRoutingConfig {
                game: AudioRouteMode::Embed,
                system: AudioRouteMode::Off,
                mic: AudioRouteMode::Off,
                separate_format: SeparateAudioFormat::Wav,
                output_device_id: None,
                input_device_id: None,
                mic_mode: MicMode::Muted,
                game_gain_pct: 100,
                mic_gain_pct: 100,
                audio_bitrate_kbps: 192,
            },
        },
        AudioPreset {
            id: "normal_full".to_string(),
            name: "全音轨正常录制".to_string(),
            description: "内嵌游戏/系统音与麦克风，开箱即看".to_string(),
            routing: AudioRoutingConfig {
                game: AudioRouteMode::Embed,
                system: AudioRouteMode::Embed,
                mic: AudioRouteMode::Embed,
                separate_format: SeparateAudioFormat::Aac,
                output_device_id: None,
                input_device_id: None,
                mic_mode: MicMode::AlwaysOn,
                game_gain_pct: 100,
                mic_gain_pct: 100,
                audio_bitrate_kbps: 192,
            },
        },
        AudioPreset {
            id: "embed_game_sep_mic".to_string(),
            name: "游戏音内嵌 + 麦克风分离".to_string(),
            description: "视频自带游戏声，麦克风独立保存为同名音轨文件，预览可自由开关麦".to_string(),
            routing: AudioRoutingConfig {
                game: AudioRouteMode::Embed,
                system: AudioRouteMode::Off,
                mic: AudioRouteMode::Separate,
                separate_format: SeparateAudioFormat::Flac,
                output_device_id: None,
                input_device_id: None,
                mic_mode: MicMode::AlwaysOn,
                game_gain_pct: 100,
                mic_gain_pct: 100,
                audio_bitrate_kbps: 192,
            },
        },
    ]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GameRuleAction {
    Replay,
    Record,
    Both,
    Ignore,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaptureTargetKind {
    Monitor,
    Window,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VideoOverride {
    pub container: Option<VideoContainer>,
    pub fps: Option<u32>,
    pub bitrate_kbps: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameRule {
    pub id: String,
    pub display_name: String,
    pub exe_name: String,
    pub window_title_contains: Option<String>,
    pub enabled: bool,
    pub action: GameRuleAction,
    pub capture_target: CaptureTargetKind,
    pub audio_preset_id: Option<String>,
    pub audio_override: Option<AudioRoutingConfig>,
    pub video_override: Option<VideoOverride>,
    #[serde(default)]
    pub draw_mouse_override: Option<bool>,
    #[serde(default)]
    pub mic_mode_override: Option<MicMode>,
}

fn default_naming_template() -> String {
    "{game}_{date}_{time}".to_string()
}

fn default_low_disk_warn_gb() -> u32 {
    15
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageConfig {
    pub output_dir: String,
    pub cache_dir: String,
    pub warn_on_system_drive: bool,
    pub max_cache_gb: u32,
    #[serde(default = "default_naming_template")]
    pub naming_template: String,
    #[serde(default = "default_low_disk_warn_gb")]
    pub low_disk_warn_gb: u32,
}

fn default_cqp_level() -> u32 {
    22
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoConfig {
    pub container: VideoContainer,
    pub codec: VideoCodec,
    pub resolution: ResolutionPreset,
    pub fps: u32,
    pub bitrate_kbps: u32,
    pub target_monitor_id: String,
    #[serde(default = "default_true")]
    pub draw_mouse: bool,
    #[serde(default)]
    pub rate_control: RateControlMode,
    #[serde(default = "default_cqp_level")]
    pub cqp_level: u32,
    #[serde(default)]
    pub encoder_preset: EncoderPreset,
}

impl Default for VideoConfig {
    fn default() -> Self {
        Self {
            container: VideoContainer::Mp4,
            codec: VideoCodec::H264,
            resolution: ResolutionPreset::P1080,
            fps: 60,
            bitrate_kbps: 18_000,
            target_monitor_id: "primary".to_string(),
            draw_mouse: true,
            rate_control: RateControlMode::Vbr,
            cqp_level: default_cqp_level(),
            encoder_preset: EncoderPreset::Balanced,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplayConfig {
    pub enabled: bool,
    /// 30s ..= 7200s (2 hours)
    pub duration_seconds: u32,
    /// 128 MB ..= 2048 MB RAM hot buffer budget before disk spill
    pub ram_budget_mb: u32,
    pub disk_spill_enabled: bool,
    #[serde(default)]
    pub save_last_seconds: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutomationConfig {
    pub autostart: bool,
    pub silent_start_to_tray: bool,
    pub destroy_webview_on_close: bool,
    pub auto_detect_fullscreen_games: bool,
    pub game_rules: Vec<GameRule>,
    #[serde(default = "default_true")]
    pub rules_enabled: bool,
    #[serde(default)]
    pub privacy_pause_on_desktop: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HotkeyConfig {
    pub save_replay: String,
    pub toggle_record: String,
    pub screenshot: String,
    pub add_bookmark: String,
    pub toggle_window: String,
    pub toggle_mic_mute: String,
    #[serde(default)]
    pub push_to_talk: String,
}

fn default_language() -> String {
    "zh-CN".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default = "default_language")]
    pub language: String,
    #[serde(default)]
    pub appearance: AppearanceConfig,
    #[serde(default)]
    pub screenshot: ScreenshotConfig,
    #[serde(default)]
    pub feedback: FeedbackConfig,
    pub storage: StorageConfig,
    pub video: VideoConfig,
    pub replay: ReplayConfig,
    pub audio: AudioRoutingConfig,
    pub audio_presets: Vec<AudioPreset>,
    pub automation: AutomationConfig,
    pub hotkeys: HotkeyConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EffectiveSessionConfig {
    pub profile_name: String,
    pub matched_rule_id: Option<String>,
    pub action: GameRuleAction,
    pub capture_target: CaptureTargetKind,
    pub video: VideoConfig,
    pub audio: AudioRoutingConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DriveInfo {
    pub letter: String,
    pub free_gb: f64,
    pub total_gb: f64,
    pub is_system_drive: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        let base = pick_default_data_root();
        let output_dir = base.join("Recordings").to_string_lossy().to_string();
        let cache_dir = base.join("Cache").to_string_lossy().to_string();

        Self {
            language: default_language(),
            appearance: AppearanceConfig::default(),
            screenshot: ScreenshotConfig::default(),
            feedback: FeedbackConfig::default(),
            storage: StorageConfig {
                output_dir,
                cache_dir,
                warn_on_system_drive: true,
                max_cache_gb: 40,
                naming_template: default_naming_template(),
                low_disk_warn_gb: default_low_disk_warn_gb(),
            },
            video: VideoConfig {
                container: VideoContainer::Mp4,
                codec: VideoCodec::H264,
                resolution: ResolutionPreset::P1080,
                fps: 60,
                bitrate_kbps: 18_000,
                target_monitor_id: "primary".to_string(),
                draw_mouse: true,
                rate_control: RateControlMode::Vbr,
                cqp_level: default_cqp_level(),
                encoder_preset: EncoderPreset::Balanced,
            },
            replay: ReplayConfig {
                enabled: true,
                duration_seconds: 300,
                ram_budget_mb: 512,
                disk_spill_enabled: true,
                save_last_seconds: None,
            },
            audio: AudioRoutingConfig::default(),
            audio_presets: default_audio_presets(),
            automation: AutomationConfig {
                autostart: false,
                silent_start_to_tray: true,
                destroy_webview_on_close: true,
                auto_detect_fullscreen_games: true,
                game_rules: Vec::new(),
                rules_enabled: true,
                privacy_pause_on_desktop: false,
            },
            hotkeys: HotkeyConfig {
                save_replay: "Alt+F10".to_string(),
                toggle_record: "Alt+F9".to_string(),
                screenshot: "Alt+F1".to_string(),
                add_bookmark: "Alt+F2".to_string(),
                toggle_window: "Alt+Z".to_string(),
                toggle_mic_mute: "Alt+M".to_string(),
                push_to_talk: String::new(),
            },
        }
    }
}

impl AppConfig {
    pub fn sanitize(&mut self) {
        self.replay.duration_seconds = self.replay.duration_seconds.clamp(30, 7200);
        self.replay.ram_budget_mb = self.replay.ram_budget_mb.clamp(128, 2048);
        self.replay.save_last_seconds = self
            .replay
            .save_last_seconds
            .map(|s| s.clamp(10, self.replay.duration_seconds));
        self.storage.max_cache_gb = self.storage.max_cache_gb.clamp(2, 500);
        self.storage.low_disk_warn_gb = self.storage.low_disk_warn_gb.clamp(1, 500);
        if self.storage.naming_template.trim().is_empty() {
            self.storage.naming_template = default_naming_template();
        }
        self.video.fps = match self.video.fps {
            0..=45 => 30,
            46..=90 => 60,
            _ => 120,
        };
        self.video.bitrate_kbps = self.video.bitrate_kbps.clamp(2_000, 120_000);
        self.video.cqp_level = self.video.cqp_level.clamp(14, 36);
        self.audio.game_gain_pct = self.audio.game_gain_pct.clamp(0, 200);
        self.audio.mic_gain_pct = self.audio.mic_gain_pct.clamp(0, 200);
        self.audio.audio_bitrate_kbps = match self.audio.audio_bitrate_kbps {
            0..=159 => 128,
            160..=255 => 192,
            _ => 320,
        };
        self.screenshot.jpg_quality = self.screenshot.jpg_quality.clamp(50, 100);
        self.appearance.font_scale_pct = match self.appearance.font_scale_pct {
            0..=94 => 90,
            95..=104 => 100,
            _ => 110,
        };
        if self.language != "zh-CN" && self.language != "en-US" {
            self.language = default_language();
        }
        if self.audio_presets.is_empty() {
            self.audio_presets = default_audio_presets();
        }
    }

    pub fn resolve_effective_config(
        &self,
        exe_name: Option<&str>,
        window_title: Option<&str>,
    ) -> EffectiveSessionConfig {
        let matched = if self.automation.rules_enabled {
            exe_name.and_then(|exe| {
                let exe_lower = exe.to_ascii_lowercase();
                self.automation.game_rules.iter().find(|r| {
                    if !r.enabled {
                        return false;
                    }
                    let exe_match = r.exe_name.to_ascii_lowercase() == exe_lower;
                    if !exe_match {
                        return false;
                    }
                    match (&r.window_title_contains, window_title) {
                        (Some(needle), Some(title)) if !needle.trim().is_empty() => {
                            title.to_ascii_lowercase().contains(&needle.to_ascii_lowercase())
                        }
                        (Some(needle), None) if !needle.trim().is_empty() => false,
                        _ => true,
                    }
                })
            })
        } else {
            None
        };

        if let Some(rule) = matched {
            let mut audio = if let Some(ref ov) = rule.audio_override {
                ov.clone()
            } else if let Some(ref pid) = rule.audio_preset_id {
                self.audio_presets
                    .iter()
                    .find(|p| p.id == *pid)
                    .map(|p| {
                        let mut r = p.routing.clone();
                        if r.output_device_id.is_none() {
                            r.output_device_id = self.audio.output_device_id.clone();
                        }
                        if r.input_device_id.is_none() {
                            r.input_device_id = self.audio.input_device_id.clone();
                        }
                        r.game_gain_pct = self.audio.game_gain_pct;
                        r.mic_gain_pct = self.audio.mic_gain_pct;
                        r.audio_bitrate_kbps = self.audio.audio_bitrate_kbps;
                        r
                    })
                    .unwrap_or_else(|| self.audio.clone())
            } else {
                self.audio.clone()
            };
            if let Some(mm) = rule.mic_mode_override {
                audio.mic_mode = mm;
            }

            let mut video = self.video.clone();
            if let Some(ref vo) = rule.video_override {
                if let Some(c) = vo.container {
                    video.container = c;
                }
                if let Some(f) = vo.fps {
                    video.fps = f;
                }
                if let Some(b) = vo.bitrate_kbps {
                    video.bitrate_kbps = b;
                }
            }
            if let Some(dm) = rule.draw_mouse_override {
                video.draw_mouse = dm;
            }

            EffectiveSessionConfig {
                profile_name: rule.display_name.clone(),
                matched_rule_id: Some(rule.id.clone()),
                action: rule.action,
                capture_target: rule.capture_target,
                video,
                audio,
            }
        } else {
            EffectiveSessionConfig {
                profile_name: "默认配置".to_string(),
                matched_rule_id: None,
                action: GameRuleAction::Replay,
                capture_target: CaptureTargetKind::Monitor,
                video: self.video.clone(),
                audio: self.audio.clone(),
            }
        }
    }
}

pub fn config_file_path() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("LoveOpReplay").join("config.json")
}

pub fn load_config() -> AppConfig {
    let path = config_file_path();
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(mut cfg) = serde_json::from_str::<AppConfig>(&raw) {
            cfg.sanitize();
            return cfg;
        }
    }
    AppConfig::default()
}

pub fn save_config(cfg: &AppConfig) -> Result<(), String> {
    let path = config_file_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("创建配置目录失败: {e}"))?;
    }
    let json = serde_json::to_string_pretty(cfg).map_err(|e| format!("序列化配置失败: {e}"))?;
    fs::write(&path, json).map_err(|e| format!("写入配置失败: {e}"))
}

pub fn is_system_drive_path(path: &str) -> bool {
    let trimmed = path.trim();
    if trimmed.len() >= 2 && trimmed.as_bytes()[1] == b':' {
        trimmed.as_bytes()[0].eq_ignore_ascii_case(&b'C')
    } else {
        false
    }
}

pub fn pick_best_non_system_drive(drives: &[DriveInfo]) -> Option<String> {
    drives
        .iter()
        .filter(|d| !d.is_system_drive)
        .max_by(|a, b| a.free_gb.total_cmp(&b.free_gb))
        .map(|d| d.letter.clone())
}

pub fn pick_default_data_root() -> PathBuf {
    let drives = enumerate_drives();
    if let Some(letter) = pick_best_non_system_drive(&drives) {
        return PathBuf::from(format!("{letter}\\LoveOp"));
    }
    PathBuf::from("C:\\LoveOp")
}

#[cfg(windows)]
pub fn enumerate_drives() -> Vec<DriveInfo> {
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetLogicalDrives};

    let mask = unsafe { GetLogicalDrives() };
    let mut result = Vec::new();
    for idx in 0..26u32 {
        if (mask & (1u32 << idx)) == 0 {
            continue;
        }
        let ch = (b'A' + idx as u8) as char;
        let letter = format!("{ch}:");
        let root = format!("{letter}\\");
        let wide: Vec<u16> = root.encode_utf16().chain(std::iter::once(0)).collect();
        let mut free_avail = 0u64;
        let mut total_bytes = 0u64;
        let mut total_free = 0u64;
        let ok = unsafe {
            GetDiskFreeSpaceExW(
                PCWSTR(wide.as_ptr()),
                Some(&mut free_avail),
                Some(&mut total_bytes),
                Some(&mut total_free),
            )
            .is_ok()
        };
        if ok && total_bytes > 0 {
            result.push(DriveInfo {
                letter,
                free_gb: ((free_avail as f64 / (1024.0 * 1024.0 * 1024.0)) * 10.0).round() / 10.0,
                total_gb: ((total_bytes as f64 / (1024.0 * 1024.0 * 1024.0)) * 10.0).round() / 10.0,
                is_system_drive: ch.eq_ignore_ascii_case(&'C'),
            });
        }
    }
    result
}

#[cfg(not(windows))]
pub fn enumerate_drives() -> Vec<DriveInfo> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_clamps_replay_bounds() {
        let mut cfg = AppConfig::default();
        cfg.replay.duration_seconds = 99_999;
        cfg.replay.ram_budget_mb = 10;
        cfg.video.fps = 75;
        cfg.sanitize();
        assert_eq!(cfg.replay.duration_seconds, 7200);
        assert_eq!(cfg.replay.ram_budget_mb, 128);
        assert_eq!(cfg.video.fps, 60);
    }

    #[test]
    fn pick_best_non_system_drive_skips_c() {
        let drives = vec![
            DriveInfo {
                letter: "C:".into(),
                free_gb: 500.0,
                total_gb: 1000.0,
                is_system_drive: true,
            },
            DriveInfo {
                letter: "E:".into(),
                free_gb: 96.1,
                total_gb: 271.5,
                is_system_drive: false,
            },
            DriveInfo {
                letter: "G:".into(),
                free_gb: 147.9,
                total_gb: 200.0,
                is_system_drive: false,
            },
        ];
        assert_eq!(pick_best_non_system_drive(&drives).as_deref(), Some("G:"));
    }

    #[test]
    fn resolve_effective_config_applies_per_game_audio_preset() {
        let mut cfg = AppConfig::default();
        cfg.automation.game_rules.push(GameRule {
            id: "rule-val".into(),
            display_name: "无畏契约".into(),
            exe_name: "VALORANT-Win64-Shipping.exe".into(),
            window_title_contains: None,
            enabled: true,
            action: GameRuleAction::Replay,
            capture_target: CaptureTargetKind::Window,
            audio_preset_id: Some("game_only_no_mic".into()),
            audio_override: None,
            video_override: Some(VideoOverride {
                container: Some(VideoContainer::Mkv),
                fps: Some(120),
                bitrate_kbps: None,
            }),
            draw_mouse_override: Some(false),
            mic_mode_override: Some(MicMode::PushToTalk),
        });

        let eff = cfg.resolve_effective_config(Some("valorant-win64-shipping.exe"), Some("VALORANT"));
        assert_eq!(eff.matched_rule_id.as_deref(), Some("rule-val"));
        assert_eq!(eff.audio.game, AudioRouteMode::Embed);
        assert_eq!(eff.audio.mic, AudioRouteMode::Off);
        assert_eq!(eff.audio.mic_mode, MicMode::PushToTalk);
        assert_eq!(eff.video.container, VideoContainer::Mkv);
        assert_eq!(eff.video.fps, 120);
        assert!(!eff.video.draw_mouse);
        assert_eq!(eff.capture_target, CaptureTargetKind::Window);

        // When global rules_enabled = false, bypass per-game rule and use global defaults.
        cfg.automation.rules_enabled = false;
        let bypassed = cfg.resolve_effective_config(Some("valorant-win64-shipping.exe"), Some("VALORANT"));
        assert!(bypassed.matched_rule_id.is_none());
        assert!(bypassed.video.draw_mouse);
    }

    #[test]
    fn old_minimal_config_deserializes_with_new_defaults() {
        let mut base = AppConfig::default();
        base.appearance.theme = ThemeId::DarkroomBlue;
        let json = serde_json::to_string(&base).unwrap();
        let parsed: AppConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.appearance.theme, ThemeId::DarkroomBlue);
        assert!(parsed.screenshot.copy_to_clipboard);
        assert_eq!(parsed.storage.naming_template, "{game}_{date}_{time}");
        assert_eq!(parsed.storage.low_disk_warn_gb, 15);
    }

    #[test]
    fn is_system_drive_detects_c_case_insensitively() {
        assert!(is_system_drive_path("C:\\LoveOp"));
        assert!(is_system_drive_path("c:/Recordings"));
        assert!(!is_system_drive_path("G:\\LoveOp"));
    }
}
