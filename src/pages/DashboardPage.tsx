import {
  BookmarkPlus,
  Camera,
  Circle,
  Disc3,
  FolderOpen,
  Mic,
  MicOff,
  RotateCcw,
} from "lucide-react";
import { useState } from "react";
import { AUDIO_MODE_LABEL, RESOLUTION_LABEL, formatBytes, formatDuration } from "../api/client";
import { useI18n } from "../i18n";
import type {
  AppConfig,
  AudioPreset,
  ResolutionPreset,
  RuntimeSnapshot,
} from "../types/ipc";

interface DashboardPageProps {
  config: AppConfig;
  snapshot: RuntimeSnapshot;
  onToggleReplay: (enabled: boolean) => void;
  onSaveReplayDuration: (lastSeconds: number | null) => void;
  onToggleRecord: () => void;
  onToggleMicMute: () => void;
  onScreenshot: () => void;
  onAddBookmark: () => void;
  onApplyPreset: (preset: AudioPreset) => void;
  onUpdateConfig: (next: AppConfig) => void;
  onOpenOutputDir: () => void;
}

export function DashboardPage({
  config,
  snapshot,
  onToggleReplay,
  onSaveReplayDuration,
  onToggleRecord,
  onToggleMicMute,
  onScreenshot,
  onAddBookmark,
  onApplyPreset,
  onUpdateConfig,
  onOpenOutputDir,
}: DashboardPageProps) {
  const { t, locale } = useI18n();
  const isEn = locale === "en-US";
  const [confirmReplayOpen, setConfirmReplayOpen] = useState(false);
  const replayOn =
    snapshot.mode === "replay_active" || snapshot.mode === "replay_and_recording";
  const recordOn =
    snapshot.mode === "recording" || snapshot.mode === "replay_and_recording";
  const isPttMode = snapshot.effective.audio.mic_mode === "push_to_talk";

  const bufPct =
    snapshot.buffer.max_duration_ms > 0
      ? Math.min(
          100,
          (snapshot.buffer.buffered_duration_ms / snapshot.buffer.max_duration_ms) *
            100
        )
      : 0;

  return (
    <div className="p-6 space-y-5 max-w-5xl">
      {/* Top status bar */}
      <div className="flex items-start justify-between gap-4 border-b border-desk-border pb-4">
        <div>
          <h1 className="text-lg font-semibold text-desk-text">{t("dash.title")}</h1>
          <p className="text-xs text-desk-muted mt-1">{snapshot.status_message}</p>
        </div>
        <button
          onClick={onOpenOutputDir}
          className="flex items-center gap-1.5 px-3 py-1.5 text-xs bg-desk-panel hover:bg-desk-raised border border-desk-border text-desk-text shrink-0"
        >
          <FolderOpen className="w-3.5 h-3.5" />
          <span>{t("common.openFolder")}</span>
        </button>
      </div>

      {/* Primary controls */}
      <div className="grid grid-cols-2 lg:grid-cols-6 gap-2.5">
        <button
          onClick={() => setConfirmReplayOpen(true)}
          className={`flex flex-col items-start p-3.5 border text-left ${
            replayOn
              ? "bg-desk-raised border-desk-ok text-desk-text"
              : "bg-desk-panel border-desk-border hover:border-desk-borderStrong text-desk-muted hover:text-desk-text"
          }`}
        >
          <div className="flex items-center justify-between w-full mb-2">
            <RotateCcw className={`w-4 h-4 ${replayOn ? "text-desk-ok" : ""}`} />
            <span
              className={`text-[10px] font-mono px-1.5 py-0.5 border ${
                replayOn
                  ? "border-desk-ok text-desk-ok"
                  : "border-desk-border text-desk-dim"
              }`}
            >
              {snapshot.privacy_paused
                ? isEn
                  ? "Paused"
                  : "隐私暂停"
                : replayOn
                  ? t("common.running")
                  : t("common.stopped")}
            </span>
          </div>
          <span className="text-sm font-medium">{t("dash.instantReplay")}</span>
          <span className="text-[11px] font-mono text-desk-dim mt-0.5">
            {formatDuration(snapshot.buffer.buffered_duration_ms)}
          </span>
        </button>

        <button
          onClick={() => onSaveReplayDuration(null)}
          disabled={!replayOn}
          className="flex flex-col items-start p-3.5 border bg-desk-panel border-desk-border hover:border-desk-accent text-desk-text disabled:opacity-40 text-left"
        >
          <Disc3 className="w-4 h-4 mb-2 text-desk-accent" />
          <span className="text-sm font-medium">{t("dash.saveReplay")}</span>
          <span className="text-[11px] font-mono text-desk-dim mt-0.5">
            {config.hotkeys.save_replay}
          </span>
        </button>

        <button
          onClick={onToggleRecord}
          className={`flex flex-col items-start p-3.5 border text-left ${
            recordOn
              ? "bg-desk-raised border-desk-rec text-desk-text"
              : "bg-desk-panel border-desk-border hover:border-desk-borderStrong text-desk-muted hover:text-desk-text"
          }`}
        >
          <div className="flex items-center justify-between w-full mb-2">
            <Circle
              className={`w-4 h-4 ${
                recordOn ? "text-desk-rec fill-desk-rec" : ""
              }`}
            />
            <span
              className={`text-[10px] font-mono px-1.5 py-0.5 border ${
                recordOn
                  ? "border-desk-rec text-desk-rec"
                  : "border-desk-border text-desk-dim"
              }`}
            >
              {recordOn
                ? formatDuration(snapshot.recording_elapsed_ms)
                : t("common.standby")}
            </span>
          </div>
          <span className="text-sm font-medium">{t("dash.manualRecord")}</span>
          <span className="text-[11px] font-mono text-desk-dim mt-0.5">
            {config.hotkeys.toggle_record}
          </span>
        </button>

        {/* Hide global mute button when mic mode is Push-to-Talk (mutually exclusive by design). */}
        {!isPttMode ? (
          <button
            onClick={onToggleMicMute}
            className={`flex flex-col items-start p-3.5 border text-left ${
              snapshot.mic_muted
                ? "bg-desk-raised border-desk-warn text-desk-text"
                : "bg-desk-panel border-desk-border hover:border-desk-borderStrong text-desk-muted hover:text-desk-text"
            }`}
          >
            <div className="flex items-center justify-between w-full mb-2">
              {snapshot.mic_muted ? (
                <MicOff className="w-4 h-4 text-desk-warn" />
              ) : (
                <Mic className="w-4 h-4 text-desk-text" />
              )}
              <span className="text-[10px] font-mono text-desk-dim">
                {snapshot.mic_muted ? t("common.muted") : t("common.on")}
              </span>
            </div>
            <span className="text-sm font-medium">{t("dash.microphone")}</span>
            <span className="text-[11px] font-mono text-desk-dim mt-0.5">
              {config.hotkeys.toggle_mic_mute}
            </span>
          </button>
        ) : (
          <div className="flex flex-col items-start p-3.5 border bg-desk-panel border-desk-accent text-desk-text text-left">
            <div className="flex items-center justify-between w-full mb-2">
              <Mic className="w-4 h-4 text-desk-accent" />
              <span className="text-[10px] font-mono text-desk-accent">PTT</span>
            </div>
            <span className="text-sm font-medium">
              {isEn ? "Push-to-Talk" : "按住说话"}
            </span>
            <span className="text-[11px] font-mono text-desk-dim mt-0.5">
              {config.hotkeys.push_to_talk || (isEn ? "Unbound" : "未绑定")}
            </span>
          </div>
        )}

        <button
          onClick={onScreenshot}
          className="flex flex-col items-start p-3.5 border bg-desk-panel border-desk-border hover:border-desk-borderStrong text-desk-muted hover:text-desk-text text-left"
        >
          <Camera className="w-4 h-4 mb-2" />
          <span className="text-sm font-medium">{t("dash.screenshot")}</span>
          <span className="text-[11px] font-mono text-desk-dim mt-0.5">
            {config.hotkeys.screenshot}
          </span>
        </button>

        <button
          onClick={onAddBookmark}
          className="flex flex-col items-start p-3.5 border bg-desk-panel border-desk-border hover:border-desk-borderStrong text-desk-muted hover:text-desk-text text-left"
        >
          <BookmarkPlus className="w-4 h-4 mb-2" />
          <span className="text-sm font-medium">{t("dash.bookmark")}</span>
          <span className="text-[11px] font-mono text-desk-dim mt-0.5">
            {config.hotkeys.add_bookmark}
          </span>
        </button>
      </div>

      {/* Quick parameters bar: Resolution / FPS / Bitrate / Replay duration + live MB/min estimate */}
      <div className="bg-desk-panel border border-desk-border px-4 py-3 flex flex-wrap items-center justify-between gap-3">
        <div className="flex flex-wrap items-center gap-3 text-xs">
          <label className="flex items-center gap-1.5 text-desk-muted">
            <span>{isEn ? "Res" : "分辨率"}</span>
            <select
              value={config.video.resolution}
              onChange={(e) =>
                onUpdateConfig({
                  ...config,
                  video: {
                    ...config.video,
                    resolution: e.target.value as ResolutionPreset,
                  },
                })
              }
              className="bg-desk-bg border border-desk-border px-2 py-1 text-xs font-mono text-desk-text outline-none"
            >
              <option value="p720">720p</option>
              <option value="p1080">1080p</option>
              <option value="p1440">2K</option>
              <option value="p2160">4K</option>
            </select>
          </label>

          <label className="flex items-center gap-1.5 text-desk-muted">
            <span>{isEn ? "FPS" : "帧率"}</span>
            <select
              value={config.video.fps}
              onChange={(e) =>
                onUpdateConfig({
                  ...config,
                  video: { ...config.video, fps: Number(e.target.value) },
                })
              }
              className="bg-desk-bg border border-desk-border px-2 py-1 text-xs font-mono text-desk-text outline-none"
            >
              <option value={30}>30</option>
              <option value={60}>60</option>
              <option value={120}>120</option>
            </select>
          </label>

          <label className="flex items-center gap-1.5 text-desk-muted">
            <span>{isEn ? "Bitrate" : "码率"}</span>
            <div className="flex items-center bg-desk-bg border border-desk-border focus-within:border-desk-accent">
              <input
                type="number"
                min={2}
                max={120}
                step={1}
                value={Math.round(config.video.bitrate_kbps / 1000)}
                onChange={(e) => {
                  const mbps = Number(e.target.value);
                  if (!Number.isNaN(mbps) && mbps >= 2 && mbps <= 120) {
                    onUpdateConfig({
                      ...config,
                      video: { ...config.video, bitrate_kbps: mbps * 1000 },
                    });
                  }
                }}
                className="w-12 bg-transparent px-2 py-1 text-xs font-mono text-desk-text text-right outline-none"
              />
              <span className="px-2 py-1 text-[10px] font-mono text-desk-dim bg-desk-panel border-l border-desk-border">
                Mbps
              </span>
            </div>
          </label>

          <label className="flex items-center gap-1.5 text-desk-muted">
            <span>{isEn ? "Replay" : "回放时长"}</span>
            <select
              value={config.replay.duration_seconds}
              onChange={(e) =>
                onUpdateConfig({
                  ...config,
                  replay: {
                    ...config.replay,
                    duration_seconds: Number(e.target.value),
                  },
                })
              }
              className="bg-desk-bg border border-desk-border px-2 py-1 text-xs font-mono text-desk-text outline-none"
            >
              <option value={60}>{isEn ? "1 min" : "1 分钟"}</option>
              <option value={180}>{isEn ? "3 min" : "3 分钟"}</option>
              <option value={300}>{isEn ? "5 min" : "5 分钟"}</option>
              <option value={900}>{isEn ? "15 min" : "15 分钟"}</option>
              <option value={1800}>{isEn ? "30 min" : "30 分钟"}</option>
              <option value={3600}>{isEn ? "1 hr" : "1 小时"}</option>
              <option value={7200}>{isEn ? "2 hr" : "2 小时"}</option>
            </select>
          </label>
        </div>

        <div className="text-[11px] font-mono text-desk-accent shrink-0">
          {isEn ? "Est. " : "约 "}
          {((config.video.bitrate_kbps * 60) / (8 * 1024)).toFixed(0)} MB /{" "}
          {isEn ? "min" : "分钟"}
        </div>
      </div>

      {/* Live parameters summary */}
      <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
        <div className="bg-desk-panel border border-desk-border p-4 space-y-2">
          <div className="text-[11px] uppercase tracking-wider text-desk-dim">
            {t("dash.activeTarget")}
          </div>
          <div className="text-sm font-medium text-desk-text">
            {snapshot.active_game_name}
          </div>
          <div className="text-xs text-desk-muted space-y-1 font-mono">
            <div>生效配置：{snapshot.effective.profile_name}</div>
            <div>
              规格：{RESOLUTION_LABEL[snapshot.effective.video.resolution]}{" "}
              {snapshot.effective.video.fps}fps{" "}
              {snapshot.effective.video.container.toUpperCase()}
            </div>
            <div>
              编码：{snapshot.effective.video.codec.toUpperCase()} (
              {snapshot.encoder_caps.preferred_backend})
            </div>
          </div>
        </div>

        <div className="bg-desk-panel border border-desk-border p-4 space-y-2">
          <div className="text-[11px] uppercase tracking-wider text-desk-dim">
            {t("dash.audioRouting")}
          </div>
          <div className="text-xs font-mono space-y-1.5 text-desk-text">
            <div className="flex justify-between border-b border-desk-border pb-1">
              <span className="text-desk-muted">{t("dash.gameAudio")}</span>
              <span>{AUDIO_MODE_LABEL[snapshot.effective.audio.game]}</span>
            </div>
            <div className="flex justify-between border-b border-desk-border pb-1">
              <span className="text-desk-muted">{t("dash.systemAudio")}</span>
              <span>{AUDIO_MODE_LABEL[snapshot.effective.audio.system]}</span>
            </div>
            <div className="flex justify-between">
              <span className="text-desk-muted">{t("dash.micAudio")}</span>
              <span>{AUDIO_MODE_LABEL[snapshot.effective.audio.mic]}</span>
            </div>
          </div>
          <div className="text-[11px] text-desk-dim">
            {t("dash.sepFormat")}：{snapshot.effective.audio.separate_format.toUpperCase()}
          </div>
          {/* Live flat VU meters proving real audio is entering capture */}
          <div className="space-y-1.5 pt-2 border-t border-desk-border">
            <div className="flex items-center gap-2 text-[10px] font-mono text-desk-dim">
              <span className="w-10 shrink-0">{isEn ? "SPK" : "扬声器"}</span>
              <div className="flex-1 h-1.5 bg-desk-bg border border-desk-border">
                <div
                  className="h-full bg-desk-ok transition-all duration-100"
                  style={{ width: `${Math.min(100, Math.round(snapshot.speaker_level * 100))}%` }}
                />
              </div>
              <span className="w-8 text-right">{Math.round(snapshot.speaker_level * 100)}%</span>
            </div>
            <div className="flex items-center gap-2 text-[10px] font-mono text-desk-dim">
              <span className="w-10 shrink-0">{isEn ? "MIC" : "麦克风"}</span>
              <div className="flex-1 h-1.5 bg-desk-bg border border-desk-border">
                <div
                  className={`h-full transition-all duration-100 ${
                    snapshot.mic_muted ? "bg-desk-warn" : "bg-desk-accent"
                  }`}
                  style={{ width: `${Math.min(100, Math.round(snapshot.mic_level * 100))}%` }}
                />
              </div>
              <span className="w-8 text-right">{Math.round(snapshot.mic_level * 100)}%</span>
            </div>
          </div>
        </div>

        <div className="bg-desk-panel border border-desk-border p-4 space-y-2">
          <div className="flex items-center justify-between">
            <span className="text-[11px] uppercase tracking-wider text-desk-dim">
              {t("dash.ringBuffer")}
            </span>
            <Disc3 className="w-3.5 h-3.5 text-desk-dim" />
          </div>
          <div className="text-sm font-mono text-desk-text">
            {formatDuration(snapshot.buffer.buffered_duration_ms)} /{" "}
            {formatDuration(snapshot.buffer.max_duration_ms)}
          </div>
          <div className="w-full h-1.5 bg-desk-bg border border-desk-border">
            <div
              className="h-full bg-desk-accent"
              style={{ width: `${bufPct}%` }}
            />
          </div>
          <div className="text-[11px] font-mono text-desk-dim flex justify-between">
            <span>{t("dash.ram")} {formatBytes(snapshot.buffer.ram_used_bytes)}</span>
            <span>{t("dash.diskSpill")} {formatBytes(snapshot.buffer.disk_used_bytes)}</span>
          </div>
          <div className="pt-2 border-t border-desk-border flex items-center gap-1.5 flex-wrap">
            <span className="text-[10px] text-desk-dim mr-1">
              {isEn ? "Quick Save:" : "快速保存:"}
            </span>
            {[
              { label: "30s", secs: 30 },
              { label: "1m", secs: 60 },
              { label: "5m", secs: 300 },
              { label: isEn ? "All" : "全部", secs: null },
            ].map((chip) => (
              <button
                key={chip.label}
                disabled={!replayOn}
                onClick={() => onSaveReplayDuration(chip.secs)}
                className="px-2 py-0.5 text-[10px] font-mono bg-desk-bg hover:bg-desk-raised border border-desk-border hover:border-desk-accent text-desk-muted hover:text-desk-text disabled:opacity-40"
              >
                {chip.label}
              </button>
            ))}
          </div>
        </div>
      </div>

      {/* Quick audio preset switcher */}
      <div className="space-y-2.5">
        <h2 className="text-xs font-medium uppercase tracking-wider text-desk-dim">
          {t("dash.presets")}
        </h2>
        <div className="grid grid-cols-1 md:grid-cols-2 gap-2.5">
          {config.audio_presets.map((preset) => {
            const isActive =
              config.audio.game === preset.routing.game &&
              config.audio.system === preset.routing.system &&
              config.audio.mic === preset.routing.mic &&
              config.audio.separate_format === preset.routing.separate_format;
            return (
              <button
                key={preset.id}
                onClick={() => onApplyPreset(preset)}
                className={`p-3 border text-left ${
                  isActive
                    ? "bg-desk-raised border-desk-accent text-desk-text"
                    : "bg-desk-panel border-desk-border hover:border-desk-borderStrong text-desk-muted hover:text-desk-text"
                }`}
              >
                <div className="flex items-center justify-between gap-2">
                  <span className="text-sm font-medium text-desk-text">
                    {preset.name}
                  </span>
                  <span className="text-[10px] font-mono text-desk-dim">
                    {preset.routing.separate_format.toUpperCase()}
                  </span>
                </div>
                <p className="text-xs text-desk-dim mt-1">{preset.description}</p>
              </button>
            );
          })}
        </div>
      </div>

      {snapshot.last_screenshot_path && (
        <div className="bg-desk-panel border border-desk-border px-3.5 py-2.5 text-xs font-mono text-desk-muted truncate">
          {t("dash.recentShot")}：{snapshot.last_screenshot_path}
        </div>
      )}

      {/* Double-confirmation modal for Instant Replay ON/OFF (Save Replay needs NO confirmation) */}
      {confirmReplayOpen && (
        <div className="fixed inset-0 z-50 bg-black/70 flex items-center justify-center p-4">
          <div className="bg-desk-panel border border-desk-borderStrong max-w-sm w-full p-5 space-y-4">
            <div className="space-y-1.5">
              <h3 className="text-sm font-semibold text-desk-text">
                {replayOn
                  ? isEn
                    ? "Confirm Pause Instant Replay"
                    : "确认暂停即时回放"
                  : isEn
                    ? "Confirm Start Instant Replay"
                    : "确认开启即时回放"}
              </h3>
              <p className="text-xs text-desk-muted leading-relaxed">
                {replayOn
                  ? isEn
                    ? "Pause and save the entire buffer to your library? The cache is kept if saving fails."
                    : "暂停后会自动把全部缓存保存到录像库。保存失败时保留缓存，再次开启时重试。"
                  : isEn
                    ? "Start Instant Replay now? It will stay running in the background so you can save clips anytime."
                    : "确定要开启即时回放吗？开启后将在后台常开运行，随时可按快捷键直接保存。"}
              </p>
            </div>
            <div className="flex justify-end gap-2">
              <button
                onClick={() => setConfirmReplayOpen(false)}
                className="px-3 py-1.5 text-xs bg-desk-bg hover:bg-desk-raised border border-desk-border text-desk-muted hover:text-desk-text"
              >
                {isEn ? "Cancel" : "取消"}
              </button>
              <button
                onClick={() => {
                  setConfirmReplayOpen(false);
                  onToggleReplay(!replayOn);
                }}
                className={`px-3 py-1.5 text-xs font-medium border text-white ${
                  replayOn
                    ? "bg-desk-rec border-desk-rec hover:opacity-90"
                    : "bg-desk-accent border-desk-accent hover:bg-desk-accentHover"
                }`}
              >
                {replayOn
                  ? isEn
                    ? "Save and pause"
                    : "保存并暂停"
                  : isEn
                    ? "Confirm Start"
                    : "确认开启"}
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
