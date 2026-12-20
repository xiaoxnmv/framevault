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
import { AUDIO_MODE_LABEL, RESOLUTION_LABEL, formatBytes, formatDuration } from "../api/client";
import type { AppConfig, AudioPreset, RuntimeSnapshot } from "../types/ipc";

interface DashboardPageProps {
  config: AppConfig;
  snapshot: RuntimeSnapshot;
  onToggleReplay: () => void;
  onToggleRecord: () => void;
  onToggleMicMute: () => void;
  onScreenshot: () => void;
  onAddBookmark: () => void;
  onApplyPreset: (preset: AudioPreset) => void;
  onOpenOutputDir: () => void;
}

export function DashboardPage({
  config,
  snapshot,
  onToggleReplay,
  onToggleRecord,
  onToggleMicMute,
  onScreenshot,
  onAddBookmark,
  onApplyPreset,
  onOpenOutputDir,
}: DashboardPageProps) {
  const replayOn =
    snapshot.mode === "replay_active" || snapshot.mode === "replay_and_recording";
  const recordOn =
    snapshot.mode === "recording" || snapshot.mode === "replay_and_recording";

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
          <h1 className="text-lg font-semibold text-desk-text">控制台</h1>
          <p className="text-xs text-desk-muted mt-1">{snapshot.status_message}</p>
        </div>
        <button
          onClick={onOpenOutputDir}
          className="flex items-center gap-1.5 px-3 py-1.5 text-xs bg-desk-panel hover:bg-desk-raised border border-desk-border text-desk-text shrink-0"
        >
          <FolderOpen className="w-3.5 h-3.5" />
          <span>打开录像目录</span>
        </button>
      </div>

      {/* Primary controls */}
      <div className="grid grid-cols-2 lg:grid-cols-5 gap-2.5">
        <button
          onClick={onToggleReplay}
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
              {replayOn ? "运行中" : "已停止"}
            </span>
          </div>
          <span className="text-sm font-medium">即时回放</span>
          <span className="text-[11px] font-mono text-desk-dim mt-0.5">
            {config.hotkeys.save_replay} 保存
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
              {recordOn ? "录制中" : "待命"}
            </span>
          </div>
          <span className="text-sm font-medium">手动录制</span>
          <span className="text-[11px] font-mono text-desk-dim mt-0.5">
            {config.hotkeys.toggle_record}
          </span>
        </button>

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
              {snapshot.mic_muted ? "已静音" : "开启"}
            </span>
          </div>
          <span className="text-sm font-medium">麦克风</span>
          <span className="text-[11px] font-mono text-desk-dim mt-0.5">
            {config.hotkeys.toggle_mic_mute}
          </span>
        </button>

        <button
          onClick={onScreenshot}
          className="flex flex-col items-start p-3.5 border bg-desk-panel border-desk-border hover:border-desk-borderStrong text-desk-muted hover:text-desk-text text-left"
        >
          <Camera className="w-4 h-4 mb-2" />
          <span className="text-sm font-medium">无损截图</span>
          <span className="text-[11px] font-mono text-desk-dim mt-0.5">
            {config.hotkeys.screenshot}
          </span>
        </button>

        <button
          onClick={onAddBookmark}
          className="flex flex-col items-start p-3.5 border bg-desk-panel border-desk-border hover:border-desk-borderStrong text-desk-muted hover:text-desk-text text-left"
        >
          <BookmarkPlus className="w-4 h-4 mb-2" />
          <span className="text-sm font-medium">高光打点</span>
          <span className="text-[11px] font-mono text-desk-dim mt-0.5">
            {config.hotkeys.add_bookmark}
          </span>
        </button>
      </div>

      {/* Live parameters summary */}
      <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
        <div className="bg-desk-panel border border-desk-border p-4 space-y-2">
          <div className="text-[11px] uppercase tracking-wider text-desk-dim">
            当前目标与策略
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
            当前音画分离路由
          </div>
          <div className="text-xs font-mono space-y-1.5 text-desk-text">
            <div className="flex justify-between border-b border-desk-border pb-1">
              <span className="text-desk-muted">游戏进程音</span>
              <span>{AUDIO_MODE_LABEL[snapshot.effective.audio.game]}</span>
            </div>
            <div className="flex justify-between border-b border-desk-border pb-1">
              <span className="text-desk-muted">系统总声音</span>
              <span>{AUDIO_MODE_LABEL[snapshot.effective.audio.system]}</span>
            </div>
            <div className="flex justify-between">
              <span className="text-desk-muted">麦克风</span>
              <span>{AUDIO_MODE_LABEL[snapshot.effective.audio.mic]}</span>
            </div>
          </div>
          <div className="text-[11px] text-desk-dim">
            独立音频格式：{snapshot.effective.audio.separate_format.toUpperCase()}
          </div>
        </div>

        <div className="bg-desk-panel border border-desk-border p-4 space-y-2">
          <div className="flex items-center justify-between">
            <span className="text-[11px] uppercase tracking-wider text-desk-dim">
              智能双模式环形缓冲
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
            <span>内存 {formatBytes(snapshot.buffer.ram_used_bytes)}</span>
            <span>磁盘溢写 {formatBytes(snapshot.buffer.disk_used_bytes)}</span>
          </div>
        </div>
      </div>

      {/* Quick audio preset switcher */}
      <div className="space-y-2.5">
        <h2 className="text-xs font-medium uppercase tracking-wider text-desk-dim">
          全局音画分离快捷预设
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
          最近截图：{snapshot.last_screenshot_path}
        </div>
      )}
    </div>
  );
}
