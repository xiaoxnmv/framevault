import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import type {
  AppConfig,
  AudioDeviceList,
  Bookmark,
  ClipMetadata,
  DriveInfo,
  ResolvedAppFile,
  RunningWindowInfo,
  RuntimeSnapshot,
} from "../types/ipc";

export const api = {
  getConfig: () => invoke<AppConfig>("get_config"),
  updateConfig: (config: AppConfig) => invoke<AppConfig>("update_config", { config }),
  getSnapshot: () => invoke<RuntimeSnapshot>("get_runtime_snapshot"),
  getDrives: () => invoke<DriveInfo[]>("get_drives"),
  getAudioDevices: () => invoke<AudioDeviceList>("get_audio_devices"),
  getRunningWindows: () => invoke<RunningWindowInfo[]>("get_running_windows"),
  resolveAppShortcut: (path: string) =>
    invoke<ResolvedAppFile>("resolve_app_shortcut", { path }),
  toggleReplay: () => invoke<RuntimeSnapshot>("toggle_replay"),
  saveReplay: () => invoke<ClipMetadata>("save_replay"),
  toggleRecording: () => invoke<RuntimeSnapshot>("toggle_recording"),
  toggleMicMute: () => invoke<RuntimeSnapshot>("toggle_mic_mute"),
  takeScreenshot: () => invoke<string>("take_screenshot"),
  addBookmark: (label?: string) => invoke<Bookmark>("add_bookmark", { label }),
  listClips: () => invoke<ClipMetadata[]>("list_clips"),
  getClipBookmarks: (clipId: string) => invoke<Bookmark[]>("get_clip_bookmarks", { clipId }),
  deleteClip: (clipId: string) => invoke<void>("delete_clip", { clipId }),
  trimClip: (clipId: string, startMs: number, endMs: number) =>
    invoke<ClipMetadata>("trim_clip", { clipId, startMs, endMs }),
  revealPath: (path: string) => invoke<void>("reveal_path", { path }),
  setActiveContext: (gameName: string, exeName: string | null) =>
    invoke<RuntimeSnapshot>("set_active_context", { gameName, exeName }),
  minimizeToTrayDestroyWebview: () => invoke<void>("minimize_to_tray_destroy_webview"),
  toAssetUrl: (path: string) => convertFileSrc(path),
};

export function formatDuration(ms: number): string {
  const totalSec = Math.max(0, Math.floor(ms / 1000));
  const h = Math.floor(totalSec / 3600);
  const m = Math.floor((totalSec % 3600) / 60);
  const s = totalSec % 60;
  if (h > 0) {
    return `${h}:${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
  }
  return `${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
}

export function formatRecordedAt(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(
    d.getHours()
  )}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`;
}

export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  const kb = bytes / 1024;
  if (kb < 1024) return `${kb.toFixed(1)} KB`;
  const mb = kb / 1024;
  if (mb < 1024) return `${mb.toFixed(1)} MB`;
  return `${(mb / 1024).toFixed(2)} GB`;
}

export const AUDIO_MODE_LABEL: Record<string, string> = {
  off: "关闭",
  embed: "内嵌",
  separate: "独立文件",
  both: "内嵌+独立",
};

export const RESOLUTION_LABEL: Record<string, string> = {
  p720: "1280×720",
  p1080: "1920×1080",
  p1440: "2560×1440",
  p2160: "3840×2160",
};
