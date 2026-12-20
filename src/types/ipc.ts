export type ThemeId =
  | "warm_amber"
  | "darkroom_blue"
  | "shadowplay_green"
  | "mono_contrast";
export type UiDensity = "comfortable" | "compact";
export type CornerStyle = "sharp" | "soft";
export type RateControlMode = "cbr" | "vbr" | "cqp";
export type EncoderPreset = "fast" | "balanced" | "quality";
export type MicMode = "always_on" | "muted" | "push_to_talk";
export type ScreenshotMode = "save_and_copy" | "clipboard_only" | "save_only";
export type ScreenshotFormat = "png" | "jpg";

export interface AppearanceConfig {
  theme: ThemeId;
  custom_accent_hex: string | null;
  density: UiDensity;
  corners: CornerStyle;
  font_scale_pct: number;
}

export interface ScreenshotConfig {
  mode: ScreenshotMode;
  format: ScreenshotFormat;
  jpg_quality: number;
  copy_to_clipboard: boolean;
}

export interface FeedbackConfig {
  sound_enabled: boolean;
  notify_on_save: boolean;
}

export type VideoContainer = "mp4" | "mkv";
export type VideoCodec = "h264" | "hevc" | "av1";
export type ResolutionPreset = "p720" | "p1080" | "p1440" | "p2160";
export type AudioRouteMode = "off" | "embed" | "separate" | "both";
export type SeparateAudioFormat = "aac" | "wav" | "flac";
export type GameRuleAction = "replay" | "record" | "both" | "ignore";
export type CaptureTargetKind = "monitor" | "window";
export type SessionMode =
  | "idle"
  | "replay_active"
  | "recording"
  | "replay_and_recording";

export interface AudioRoutingConfig {
  game: AudioRouteMode;
  system: AudioRouteMode;
  mic: AudioRouteMode;
  separate_format: SeparateAudioFormat;
  output_device_id: string | null;
  input_device_id: string | null;
  mic_mode: MicMode;
  game_gain_pct: number;
  mic_gain_pct: number;
  audio_bitrate_kbps: number;
}

export interface AudioDeviceInfo {
  id: string;
  name: string;
  is_default: boolean;
}

export interface AudioDeviceList {
  outputs: AudioDeviceInfo[];
  inputs: AudioDeviceInfo[];
}

export interface AudioPreset {
  id: string;
  name: string;
  description: string;
  routing: AudioRoutingConfig;
}

export interface VideoOverride {
  container: VideoContainer | null;
  fps: number | null;
  bitrate_kbps: number | null;
}

export interface GameRule {
  id: string;
  display_name: string;
  exe_name: string;
  window_title_contains: string | null;
  enabled: boolean;
  action: GameRuleAction;
  capture_target: CaptureTargetKind;
  audio_preset_id: string | null;
  audio_override: AudioRoutingConfig | null;
  video_override: VideoOverride | null;
  draw_mouse_override: boolean | null;
  mic_mode_override: MicMode | null;
}

export interface StorageConfig {
  output_dir: string;
  cache_dir: string;
  warn_on_system_drive: boolean;
  max_cache_gb: number;
  naming_template: string;
  low_disk_warn_gb: number;
}

export interface VideoConfig {
  container: VideoContainer;
  codec: VideoCodec;
  resolution: ResolutionPreset;
  fps: number;
  bitrate_kbps: number;
  target_monitor_id: string;
  draw_mouse: boolean;
  rate_control: RateControlMode;
  cqp_level: number;
  encoder_preset: EncoderPreset;
}

export interface ReplayConfig {
  enabled: boolean;
  duration_seconds: number;
  ram_budget_mb: number;
  disk_spill_enabled: boolean;
  save_last_seconds: number | null;
}

export interface AutomationConfig {
  autostart: boolean;
  silent_start_to_tray: boolean;
  destroy_webview_on_close: boolean;
  auto_detect_fullscreen_games: boolean;
  game_rules: GameRule[];
  rules_enabled: boolean;
  privacy_pause_on_desktop: boolean;
}

export interface HotkeyConfig {
  save_replay: string;
  toggle_record: string;
  screenshot: string;
  add_bookmark: string;
  toggle_window: string;
  toggle_mic_mute: string;
  push_to_talk: string;
}

export interface AppConfig {
  language: string;
  appearance: AppearanceConfig;
  screenshot: ScreenshotConfig;
  feedback: FeedbackConfig;
  storage: StorageConfig;
  video: VideoConfig;
  replay: ReplayConfig;
  audio: AudioRoutingConfig;
  audio_presets: AudioPreset[];
  automation: AutomationConfig;
  hotkeys: HotkeyConfig;
}

export interface EffectiveSessionConfig {
  profile_name: string;
  matched_rule_id: string | null;
  action: GameRuleAction;
  capture_target: CaptureTargetKind;
  video: VideoConfig;
  audio: AudioRoutingConfig;
}

export interface DriveInfo {
  letter: string;
  free_gb: number;
  total_gb: number;
  is_system_drive: boolean;
}

export interface MonitorInfo {
  id: string;
  name: string;
  device_name: string;
  is_primary: boolean;
  width: number;
  height: number;
  refresh_hz: number;
  left: number;
  top: number;
  adapter_hint: string | null;
  is_virtual: boolean;
}

export interface GpuAdapterInfo {
  name: string;
  vendor_id: number;
  dedicated_vram_mb: number;
  is_hardware: boolean;
}

export interface EncoderCapabilities {
  h264: boolean;
  hevc: boolean;
  av1: boolean;
  preferred_backend: string;
  adapters: GpuAdapterInfo[];
}

export interface RingBufferStats {
  segment_count: number;
  ram_segments: number;
  disk_segments: number;
  ram_used_bytes: number;
  disk_used_bytes: number;
  buffered_duration_ms: number;
  max_duration_ms: number;
  ram_budget_bytes: number;
}

export interface AudioTrackFile {
  source: "game" | "system" | "mic" | string;
  path: string;
  format: string;
  embedded_in_video: boolean;
}

export interface Bookmark {
  id: string;
  label: string;
  timestamp_ms: number;
  created_at_iso: string;
}

export interface ClipMetadata {
  id: string;
  game_name: string;
  exe_name: string | null;
  created_at_iso: string;
  duration_ms: number;
  container: VideoContainer;
  codec: VideoCodec;
  width: number;
  height: number;
  fps: number;
  video_path: string;
  thumb_path: string | null;
  bookmarks_path: string | null;
  bookmark_count: number;
  has_embedded_audio: boolean;
  has_mic_track: boolean;
  mic_embedded: boolean;
  separate_audio_tracks: AudioTrackFile[];
  profile_name: string;
  size_bytes: number;
  title: string | null;
  tags: string[];
  favorite: boolean;
}

export interface BatchDeleteResult {
  deleted_count: number;
  skipped_locked_count: number;
}

export interface RuntimeSnapshot {
  mode: SessionMode;
  active_game_name: string;
  active_exe_name: string | null;
  effective: EffectiveSessionConfig;
  mic_muted: boolean;
  buffer: RingBufferStats;
  recording_elapsed_ms: number;
  speaker_level: number;
  mic_level: number;
  output_drive_free_gb: number;
  low_disk_warning: boolean;
  estimated_record_minutes: number;
  privacy_paused: boolean;
  last_screenshot_path: string | null;
  last_saved_clip: ClipMetadata | null;
  status_message: string;
  encoder_caps: EncoderCapabilities;
  monitors: MonitorInfo[];
}

export interface RunningWindowInfo {
  pid: number;
  exe_name: string;
  title: string;
  is_foreground: boolean;
  is_fullscreen_like: boolean;
}

export interface ResolvedAppFile {
  display_name: string;
  exe_name: string;
  resolved_path: string;
  from_shortcut: boolean;
}
