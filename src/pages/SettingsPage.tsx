import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import {
  AlertTriangle,
  FilePlus2,
  FolderOpen,
  Plus,
  RefreshCw,
  Save,
  Search,
  Trash2,
  Upload,
} from "lucide-react";
import { useEffect, useState } from "react";
import { api } from "../api/client";
import { useI18n } from "../i18n";
import type {
  AppConfig,
  AudioDeviceList,
  AudioRouteMode,
  CaptureTargetKind,
  DriveInfo,
  EncoderCapabilities,
  GameRule,
  GameRuleAction,
  MonitorInfo,
  RunningWindowInfo,
  SeparateAudioFormat,
  VideoCodec,
  VideoContainer,
} from "../types/ipc";

type SettingsTab = "video" | "audio" | "storage" | "rules" | "hotkeys";

interface SettingsPageProps {
  config: AppConfig;
  initialTab?: SettingsTab;
  encoderCaps: EncoderCapabilities;
  monitors: MonitorInfo[];
  onSave: (next: AppConfig) => Promise<void>;
}

/** Press-to-record hotkey capture control (no manual typing required). */
function HotkeyRecorder({
  value,
  isEn,
  onChange,
}: {
  value: string;
  isEn: boolean;
  onChange: (next: string) => void;
}) {
  const [listening, setListening] = useState(false);

  useEffect(() => {
    if (!listening) return;
    const onKeyDown = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      if (e.key === "Escape") {
        setListening(false);
        return;
      }
      if (
        e.key === "Control" ||
        e.key === "Alt" ||
        e.key === "Shift" ||
        e.key === "Meta"
      ) {
        return;
      }
      const parts: string[] = [];
      if (e.ctrlKey) parts.push("Ctrl");
      if (e.altKey) parts.push("Alt");
      if (e.shiftKey) parts.push("Shift");
      if (e.metaKey) parts.push("Super");

      const code = e.code;
      let keyLabel = e.key.length === 1 ? e.key.toUpperCase() : e.key;
      if (/^F([1-9]|1[0-2])$/.test(code)) {
        keyLabel = code;
      } else if (code.startsWith("Key")) {
        keyLabel = code.slice(3);
      } else if (code.startsWith("Digit")) {
        keyLabel = code.slice(5);
      } else if (code === "Space") {
        keyLabel = "Space";
      }

      parts.push(keyLabel);
      onChange(parts.join("+"));
      setListening(false);
    };

    window.addEventListener("keydown", onKeyDown, true);
    return () => window.removeEventListener("keydown", onKeyDown, true);
  }, [listening, onChange]);

  return (
    <div className="flex items-center gap-1.5">
      <button
        type="button"
        onClick={() => setListening((v) => !v)}
        className={`min-w-[176px] px-3 py-1.5 text-xs font-mono border text-center ${
          listening
            ? "bg-desk-raised border-desk-accent text-desk-accent"
            : "bg-desk-bg hover:bg-desk-raised border-desk-border text-desk-text"
        }`}
      >
        {listening
          ? isEn
            ? "Press keys... (Esc)"
            : "请按下快捷键... (Esc)"
          : value || (isEn ? "Click to bind" : "点击录制快捷键")}
      </button>
      {value && !listening && (
        <button
          type="button"
          onClick={() => onChange("")}
          className="px-2 py-1.5 text-xs bg-desk-bg hover:bg-desk-raised border border-desk-border text-desk-dim hover:text-desk-text"
          title={isEn ? "Clear" : "清除"}
        >
          ×
        </button>
      )}
    </div>
  );
}

/** Shared numeric + range slider control for precise fine-grained tuning. */
function SliderNumberControl({
  value,
  min,
  max,
  step,
  unit,
  onChange,
}: {
  value: number;
  min: number;
  max: number;
  step: number;
  unit: string;
  onChange: (next: number) => void;
}) {
  const clamp = (n: number) => Math.min(max, Math.max(min, n));
  return (
    <div className="flex items-center gap-3 w-full max-w-md">
      <input
        type="range"
        min={min}
        max={max}
        step={step}
        value={clamp(value)}
        onChange={(e) => onChange(Number(e.target.value))}
        className="flex-1 accent-desk-accent cursor-pointer"
      />
      <div className="flex items-center bg-desk-bg border border-desk-border focus-within:border-desk-accent">
        <input
          type="number"
          min={min}
          max={max}
          step={step}
          value={value}
          onChange={(e) => {
            const parsed = Number(e.target.value);
            if (!Number.isNaN(parsed)) onChange(parsed);
          }}
          onBlur={() => onChange(clamp(value))}
          className="w-20 bg-transparent px-2 py-1 text-xs font-mono text-desk-text text-right outline-none"
        />
        <span className="pr-2 text-[11px] font-mono text-desk-dim shrink-0">
          {unit}
        </span>
      </div>
    </div>
  );
}

/** Consistent two-column setting row separated by a single clean hairline. */
function SettingRow({
  label,
  hint,
  children,
}: {
  label: string;
  hint?: string;
  children: React.ReactNode;
}) {
  return (
    <div className="flex flex-col md:flex-row md:items-center md:justify-between gap-2 md:gap-6 px-5 py-3.5 border-b border-desk-border last:border-b-0">
      <div className="min-w-0">
        <div className="text-sm text-desk-text">{label}</div>
        {hint && <div className="text-[11px] text-desk-dim mt-0.5">{hint}</div>}
      </div>
      <div className="flex items-center justify-start md:justify-end shrink-0 md:min-w-[280px]">
        {children}
      </div>
    </div>
  );
}

export function SettingsPage({
  config,
  initialTab = "video",
  encoderCaps,
  monitors,
  onSave,
}: SettingsPageProps) {
  const { t, locale } = useI18n();
  const isEn = locale === "en-US";
  const [tab, setTab] = useState<SettingsTab>(initialTab);
  const [draft, setDraft] = useState<AppConfig>(config);
  const [drives, setDrives] = useState<DriveInfo[]>([]);
  const [audioDevices, setAudioDevices] = useState<AudioDeviceList>({
    outputs: [],
    inputs: [],
  });
  const [windows, setWindows] = useState<RunningWindowInfo[]>([]);
  const [saving, setSaving] = useState(false);
  const [savedNotice, setSavedNotice] = useState<string | null>(null);
  const [ruleSearch, setRuleSearch] = useState("");
  const [ruleNotice, setRuleNotice] = useState<string | null>(null);
  const [isDragOver, setIsDragOver] = useState(false);
  const [defaultRulePresetId, setDefaultRulePresetId] =
    useState<string>("game_only_no_mic");

  useEffect(() => {
    setDraft(config);
  }, [config]);

  useEffect(() => {
    setTab(initialTab);
  }, [initialTab]);

  useEffect(() => {
    api.getDrives().then(setDrives).catch(() => {});
    api.getAudioDevices().then(setAudioDevices).catch(() => {});
    api.getRunningWindows().then(setWindows).catch(() => {});
  }, []);

  const refreshAudioDevices = () => {
    api.getAudioDevices().then(setAudioDevices).catch(() => {});
  };

  const refreshWindows = () => {
    api.getRunningWindows().then(setWindows).catch(() => {});
  };

  const handleSave = async () => {
    setSaving(true);
    try {
      await onSave(draft);
      setSavedNotice(isEn ? "Saved" : "已保存");
      window.setTimeout(() => setSavedNotice(null), 1800);
    } finally {
      setSaving(false);
    }
  };

  const appendRule = (rule: GameRule) => {
    setDraft((prev) => {
      const exists = prev.automation.game_rules.some(
        (r) => r.exe_name.toLowerCase() === rule.exe_name.toLowerCase()
      );
      if (exists) {
        setRuleNotice(t("rules.existsNotice", { exe: rule.exe_name }));
        return prev;
      }
      setRuleNotice(
        t("rules.addedNotice", { name: rule.display_name, exe: rule.exe_name })
      );
      return {
        ...prev,
        automation: {
          ...prev.automation,
          game_rules: [rule, ...prev.automation.game_rules],
        },
      };
    });
  };

  const handleImportPaths = async (paths: string[]) => {
    for (const p of paths) {
      try {
        const resolved = await api.resolveAppShortcut(p);
        appendRule({
          id: `rule-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
          display_name: resolved.display_name,
          exe_name: resolved.exe_name,
          window_title_contains: null,
          enabled: true,
          action: "replay",
          capture_target: "window",
          audio_preset_id: defaultRulePresetId || null,
          audio_override: null,
          video_override: null,
        });
      } catch (err) {
        setRuleNotice(String(err));
      }
    }
  };

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    getCurrentWebview()
      .onDragDropEvent((event) => {
        if (event.payload.type === "over" || event.payload.type === "enter") {
          setIsDragOver(true);
        } else if (event.payload.type === "leave") {
          setIsDragOver(false);
        } else if (event.payload.type === "drop") {
          setIsDragOver(false);
          if (event.payload.paths.length > 0) {
            setTab("rules");
            handleImportPaths(event.payload.paths);
          }
        }
      })
      .then((fn) => {
        unlisten = fn;
      })
      .catch(() => {});
    return () => {
      unlisten?.();
    };
  }, [defaultRulePresetId]);

  const pickAppFile = async () => {
    const selected = await openDialog({
      multiple: true,
      filters: [{ name: "Executable / Shortcut", extensions: ["exe", "lnk"] }],
    });
    if (typeof selected === "string") {
      await handleImportPaths([selected]);
    } else if (Array.isArray(selected) && selected.length > 0) {
      await handleImportPaths(selected);
    }
  };

  const addRuleFromWindow = (win: RunningWindowInfo) => {
    appendRule({
      id: `rule-${Date.now()}`,
      display_name: win.exe_name.replace(/\.exe$/i, ""),
      exe_name: win.exe_name,
      window_title_contains: null,
      enabled: true,
      action: "replay",
      capture_target: "window",
      audio_preset_id: defaultRulePresetId || null,
      audio_override: null,
      video_override: null,
    });
  };

  const updateRule = (id: string, patch: Partial<GameRule>) => {
    setDraft({
      ...draft,
      automation: {
        ...draft.automation,
        game_rules: draft.automation.game_rules.map((r) =>
          r.id === id ? { ...r, ...patch } : r
        ),
      },
    });
  };

  const deleteRule = (id: string) => {
    setDraft({
      ...draft,
      automation: {
        ...draft.automation,
        game_rules: draft.automation.game_rules.filter((r) => r.id !== id),
      },
    });
  };

  const pickDirectory = async (target: "output_dir" | "cache_dir") => {
    const selected = await openDialog({
      directory: true,
      multiple: false,
      defaultPath: draft.storage[target],
    });
    if (typeof selected === "string" && selected.length > 0) {
      setDraft({
        ...draft,
        storage: { ...draft.storage, [target]: selected },
      });
    }
  };

  const isCPath = (p: string) => /^[cC]:/.test(p.trim());

  const tabs: { id: SettingsTab; label: string }[] = [
    { id: "video", label: t("settings.tab.video") },
    { id: "audio", label: t("settings.tab.audio") },
    { id: "storage", label: t("settings.tab.storage") },
    { id: "rules", label: t("settings.tab.rules") },
    { id: "hotkeys", label: t("settings.tab.hotkeys") },
  ];

  const q = ruleSearch.trim().toLowerCase();
  const visibleRules = q
    ? draft.automation.game_rules.filter(
        (r) =>
          r.display_name.toLowerCase().includes(q) ||
          r.exe_name.toLowerCase().includes(q)
      )
    : draft.automation.game_rules;

  return (
    <div className="flex flex-col h-full">
      {/* Sticky header with tabs, language selector, and save */}
      <div className="sticky top-0 z-10 bg-desk-bg border-b border-desk-border px-6 pt-4">
        <div className="flex items-center justify-between gap-4 pb-3">
          <h1 className="text-lg font-semibold text-desk-text">
            {t("settings.title")}
          </h1>
          <div className="flex items-center gap-3">
            {savedNotice && (
              <span className="text-xs font-mono text-desk-ok">{savedNotice}</span>
            )}
            <label className="flex items-center gap-2 text-xs text-desk-muted">
              <span>{t("settings.language")}</span>
              <select
                value={draft.language}
                onChange={(e) => {
                  const next = { ...draft, language: e.target.value };
                  setDraft(next);
                  onSave(next).catch(() => {});
                }}
                className="bg-desk-panel border border-desk-border px-2 py-1 text-xs text-desk-text outline-none"
              >
                <option value="zh-CN">简体中文</option>
                <option value="en-US">English</option>
              </select>
            </label>
            <button
              onClick={handleSave}
              disabled={saving}
              className="flex items-center gap-1.5 px-3.5 py-1.5 text-xs bg-desk-accent hover:bg-desk-accentHover text-white font-medium border border-desk-accent"
            >
              <Save className="w-3.5 h-3.5" />
              <span>{saving ? t("common.saving") : t("common.save")}</span>
            </button>
          </div>
        </div>

        <div className="flex gap-1">
          {tabs.map((item) => (
            <button
              key={item.id}
              onClick={() => setTab(item.id)}
              className={`px-4 py-2 text-xs border-b-2 ${
                tab === item.id
                  ? "border-desk-accent text-desk-text font-medium"
                  : "border-transparent text-desk-muted hover:text-desk-text"
              }`}
            >
              {item.label}
            </button>
          ))}
        </div>
      </div>

      {/* Main scrollable content */}
      <div key={tab} className="desk-view-enter p-6 max-w-5xl w-full space-y-5">
        {/* VIDEO & DISPLAY */}
        {tab === "video" && (
          <div className="space-y-5">
            <section className="bg-desk-panel border border-desk-border">
              <SettingRow
                label={isEn ? "Target Display" : "目标显示器"}
                hint={
                  isEn
                    ? "Select physical or virtual monitor for capture"
                    : "选择要捕获的物理屏或虚拟屏"
                }
              >
                <select
                  value={draft.video.target_monitor_id}
                  onChange={(e) =>
                    setDraft({
                      ...draft,
                      video: { ...draft.video, target_monitor_id: e.target.value },
                    })
                  }
                  className="w-full max-w-md bg-desk-bg border border-desk-border px-2.5 py-1.5 text-xs text-desk-text outline-none"
                >
                  {monitors.map((m) => (
                    <option key={m.id} value={m.id}>
                      {m.name} {m.adapter_hint ? `— ${m.adapter_hint}` : ""}
                    </option>
                  ))}
                  {monitors.length === 0 && (
                    <option value="primary">
                      {isEn ? "Primary Display" : "主显示器"}
                    </option>
                  )}
                </select>
              </SettingRow>

              <SettingRow
                label={isEn ? "Resolution & Frame Rate" : "分辨率与帧率"}
              >
                <div className="flex gap-2">
                  <select
                    value={draft.video.resolution}
                    onChange={(e) =>
                      setDraft({
                        ...draft,
                        video: {
                          ...draft.video,
                          resolution: e.target.value as AppConfig["video"]["resolution"],
                        },
                      })
                    }
                    className="bg-desk-bg border border-desk-border px-2.5 py-1.5 text-xs text-desk-text outline-none"
                  >
                    <option value="p720">1280×720</option>
                    <option value="p1080">1920×1080</option>
                    <option value="p1440">2560×1440 (2K)</option>
                    <option value="p2160">3840×2160 (4K)</option>
                  </select>
                  <select
                    value={draft.video.fps}
                    onChange={(e) =>
                      setDraft({
                        ...draft,
                        video: { ...draft.video, fps: Number(e.target.value) },
                      })
                    }
                    className="bg-desk-bg border border-desk-border px-2.5 py-1.5 text-xs text-desk-text outline-none"
                  >
                    <option value={30}>30 fps</option>
                    <option value={60}>60 fps</option>
                    <option value={120}>120 fps</option>
                  </select>
                </div>
              </SettingRow>

              <SettingRow
                label={isEn ? "Container & Hardware Codec" : "容器与硬件编码"}
                hint={encoderCaps.preferred_backend}
              >
                <div className="flex gap-2">
                  <select
                    value={draft.video.container}
                    onChange={(e) =>
                      setDraft({
                        ...draft,
                        video: {
                          ...draft.video,
                          container: e.target.value as VideoContainer,
                        },
                      })
                    }
                    className="bg-desk-bg border border-desk-border px-2.5 py-1.5 text-xs text-desk-text outline-none"
                  >
                    <option value="mp4">MP4</option>
                    <option value="mkv">MKV</option>
                  </select>
                  <select
                    value={draft.video.codec}
                    onChange={(e) =>
                      setDraft({
                        ...draft,
                        video: {
                          ...draft.video,
                          codec: e.target.value as VideoCodec,
                        },
                      })
                    }
                    className="bg-desk-bg border border-desk-border px-2.5 py-1.5 text-xs text-desk-text outline-none"
                  >
                    <option value="h264">H.264 (AVC)</option>
                    <option value="hevc" disabled={!encoderCaps.hevc}>
                      H.265 (HEVC){!encoderCaps.hevc ? " — N/A" : ""}
                    </option>
                    <option value="av1" disabled={!encoderCaps.av1}>
                      AV1{!encoderCaps.av1 ? (isEn ? " — Unsupported" : " — 本机不支持") : ""}
                    </option>
                  </select>
                </div>
              </SettingRow>

              <SettingRow
                label={isEn ? "Target Bitrate" : "目标码率"}
                hint={
                  isEn
                    ? "Drag slider or type exact Mbps"
                    : "可拖动滑块，也可直接输入精确数值"
                }
              >
                <SliderNumberControl
                  value={Math.round(draft.video.bitrate_kbps / 1000)}
                  min={2}
                  max={120}
                  step={1}
                  unit="Mbps"
                  onChange={(mbps) =>
                    setDraft({
                      ...draft,
                      video: { ...draft.video, bitrate_kbps: mbps * 1000 },
                    })
                  }
                />
              </SettingRow>
            </section>

            {/* Detected GPUs */}
            <section className="bg-desk-panel border border-desk-border">
              <div className="px-5 py-2.5 border-b border-desk-border text-[11px] uppercase tracking-wider text-desk-dim">
                {isEn ? "Detected GPU Adapters" : "已探测到的显卡适配器"}
              </div>
              <div className="divide-y divide-desk-border">
                {encoderCaps.adapters.map((a, i) => (
                  <div
                    key={`${a.name}-${i}`}
                    className="px-5 py-2.5 flex items-center justify-between text-xs"
                  >
                    <span className="text-desk-text">{a.name}</span>
                    <span className="font-mono text-desk-dim">
                      {a.dedicated_vram_mb > 0
                        ? `${a.dedicated_vram_mb} MB`
                        : isEn
                          ? "Shared"
                          : "共享"}
                    </span>
                  </div>
                ))}
              </div>
            </section>
          </div>
        )}

        {/* AUDIO SEPARATION */}
        {tab === "audio" && (
          <div className="space-y-5">
            <section className="bg-desk-panel border border-desk-border">
              <div className="px-5 py-3 border-b border-desk-border flex items-center justify-between">
                <span className="text-xs font-medium text-desk-text">
                  {isEn ? "Audio Capture Devices" : "音频采集设备选择"}
                </span>
                <button
                  onClick={refreshAudioDevices}
                  className="flex items-center gap-1 text-[11px] text-desk-muted hover:text-desk-text"
                >
                  <RefreshCw className="w-3 h-3" />
                  <span>{t("common.refresh")}</span>
                </button>
              </div>

              <SettingRow
                label={isEn ? "Speaker / Output Device" : "扬声器 / 输出设备"}
                hint={
                  isEn
                    ? "Device recorded for game/system loopback audio"
                    : "选择要录制系统/游戏声音的播放设备（如耳机或扬声器）"
                }
              >
                <select
                  value={draft.audio.output_device_id ?? ""}
                  onChange={(e) =>
                    setDraft({
                      ...draft,
                      audio: {
                        ...draft.audio,
                        output_device_id: e.target.value || null,
                      },
                    })
                  }
                  className="w-full max-w-md bg-desk-bg border border-desk-border px-2.5 py-1.5 text-xs text-desk-text outline-none"
                >
                  <option value="">
                    {isEn ? "System Default Output" : "跟随系统默认扬声器"}
                  </option>
                  {audioDevices.outputs.map((d) => (
                    <option key={d.id} value={d.id}>
                      {d.name}
                      {d.is_default ? (isEn ? " (Default)" : "（默认）") : ""}
                    </option>
                  ))}
                </select>
              </SettingRow>

              <SettingRow
                label={isEn ? "Microphone / Input Device" : "麦克风 / 输入设备"}
                hint={
                  isEn
                    ? "Pick exact microphone so audio never switches mid-recording"
                    : "锁定要录制的麦克风，避免录制中途设备切换导致无声"
                }
              >
                <select
                  value={draft.audio.input_device_id ?? ""}
                  onChange={(e) =>
                    setDraft({
                      ...draft,
                      audio: {
                        ...draft.audio,
                        input_device_id: e.target.value || null,
                      },
                    })
                  }
                  className="w-full max-w-md bg-desk-bg border border-desk-border px-2.5 py-1.5 text-xs text-desk-text outline-none"
                >
                  <option value="">
                    {isEn ? "System Default Microphone" : "跟随系统默认麦克风"}
                  </option>
                  {audioDevices.inputs.map((d) => (
                    <option key={d.id} value={d.id}>
                      {d.name}
                      {d.is_default ? (isEn ? " (Default)" : "（默认）") : ""}
                    </option>
                  ))}
                </select>
              </SettingRow>
            </section>

            <section className="bg-desk-panel border border-desk-border">
            {(
              [
                {
                  key: "game",
                  label: t("dash.gameAudio"),
                  hint: isEn
                    ? "Process loopback — game only, excludes music/browser"
                    : "进程级捕获，只录游戏声音，过滤音乐和浏览器",
                },
                {
                  key: "system",
                  label: t("dash.systemAudio"),
                  hint: isEn
                    ? "All desktop playback output"
                    : "桌面所有播放输出声音",
                },
                {
                  key: "mic",
                  label: t("dash.micAudio"),
                  hint: isEn
                    ? "Preview shows mic toggle only when enabled"
                    : "仅在启用时，视频预览页才会显示麦克风开关",
                },
              ] as const
            ).map((row) => (
              <SettingRow key={row.key} label={row.label} hint={row.hint}>
                <select
                  value={draft.audio[row.key]}
                  onChange={(e) =>
                    setDraft({
                      ...draft,
                      audio: {
                        ...draft.audio,
                        [row.key]: e.target.value as AudioRouteMode,
                      },
                    })
                  }
                  className="bg-desk-bg border border-desk-border px-2.5 py-1.5 text-xs text-desk-text w-44 outline-none"
                >
                  <option value="off">{isEn ? "Off" : "关闭（不录制）"}</option>
                  <option value="embed">{isEn ? "Embed in video" : "内嵌进视频"}</option>
                  <option value="separate">
                    {isEn ? "Separate file only" : "仅导出独立文件"}
                  </option>
                  <option value="both">
                    {isEn ? "Embed + Separate" : "内嵌 + 独立文件"}
                  </option>
                </select>
              </SettingRow>
            ))}

            <SettingRow
              label={t("dash.sepFormat")}
              hint={
                isEn
                  ? "Standard format for standalone audio files"
                  : "独立伴生音频文件的输出格式"
              }
            >
              <select
                value={draft.audio.separate_format}
                onChange={(e) =>
                  setDraft({
                    ...draft,
                    audio: {
                      ...draft.audio,
                      separate_format: e.target.value as SeparateAudioFormat,
                    },
                  })
                }
                className="bg-desk-bg border border-desk-border px-2.5 py-1.5 text-xs text-desk-text w-44 outline-none"
              >
                <option value="wav">WAV (PCM Lossless)</option>
                <option value="flac">FLAC (Lossless)</option>
                <option value="aac">AAC (Compact)</option>
              </select>
            </SettingRow>
            </section>
          </div>
        )}

        {/* REPLAY & STORAGE — BOTH SLIDER AND NUMERIC INPUT */}
        {tab === "storage" && (
          <div className="space-y-5">
            <section className="bg-desk-panel border border-desk-border">
              <SettingRow
                label={isEn ? "Instant Replay Duration" : "即时回放时长"}
                hint={
                  isEn
                    ? "30s – 7200s (up to 2 hours). Drag or type exact seconds"
                    : "范围 30 ~ 7200 秒（最高 2 小时），支持拖动或直接输入精确秒数"
                }
              >
                <SliderNumberControl
                  value={draft.replay.duration_seconds}
                  min={30}
                  max={7200}
                  step={30}
                  unit={isEn ? "s" : "秒"}
                  onChange={(sec) =>
                    setDraft({
                      ...draft,
                      replay: { ...draft.replay, duration_seconds: sec },
                    })
                  }
                />
              </SettingRow>

              <SettingRow
                label={isEn ? "RAM Hot Buffer Budget" : "内存热缓冲上限"}
                hint={
                  isEn
                    ? "128 – 2048 MB. Older segments spill to disk automatically"
                    : "范围 128 ~ 2048 MB，超出后自动溢写到下方缓存目录"
                }
              >
                <SliderNumberControl
                  value={draft.replay.ram_budget_mb}
                  min={128}
                  max={2048}
                  step={64}
                  unit="MB"
                  onChange={(mb) =>
                    setDraft({
                      ...draft,
                      replay: { ...draft.replay, ram_budget_mb: mb },
                    })
                  }
                />
              </SettingRow>

              <SettingRow
                label={isEn ? "Max Disk Spill Cache" : "磁盘缓存上限"}
                hint={
                  isEn
                    ? "2 – 500 GB limit for segmented replay cache"
                    : "分段回放缓存最大占用空间（2 ~ 500 GB）"
                }
              >
                <SliderNumberControl
                  value={draft.storage.max_cache_gb}
                  min={2}
                  max={500}
                  step={1}
                  unit="GB"
                  onChange={(gb) =>
                    setDraft({
                      ...draft,
                      storage: { ...draft.storage, max_cache_gb: gb },
                    })
                  }
                />
              </SettingRow>

              <SettingRow
                label={isEn ? "Hybrid Disk Spill" : "启用智能双模式溢写"}
                hint={
                  isEn
                    ? "Required for 1–2 hour replays without filling RAM"
                    : "开启后支持 1~2 小时超长回放且不爆内存"
                }
              >
                <input
                  type="checkbox"
                  checked={draft.replay.disk_spill_enabled}
                  onChange={(e) =>
                    setDraft({
                      ...draft,
                      replay: {
                        ...draft.replay,
                        disk_spill_enabled: e.target.checked,
                      },
                    })
                  }
                  className="w-4 h-4 accent-desk-accent"
                />
              </SettingRow>
            </section>

            <section className="bg-desk-panel border border-desk-border">
              {(
                [
                  {
                    key: "output_dir",
                    label: isEn ? "Recordings Output Path" : "录像与截图输出目录",
                  },
                  {
                    key: "cache_dir",
                    label: isEn ? "Replay Temp Cache Path" : "回放临时缓存目录",
                  },
                ] as const
              ).map((field) => (
                <div
                  key={field.key}
                  className="px-5 py-3.5 border-b border-desk-border last:border-b-0 space-y-2"
                >
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-sm text-desk-text">{field.label}</span>
                    {isCPath(draft.storage[field.key]) && (
                      <span className="flex items-center gap-1 text-[11px] text-desk-warn">
                        <AlertTriangle className="w-3 h-3" />
                        <span>
                          {isEn
                            ? "System drive (C:) — non-C recommended"
                            : "位于系统盘 C 盘，建议改用其他盘"}
                        </span>
                      </span>
                    )}
                  </div>
                  <div className="flex gap-2">
                    <input
                      value={draft.storage[field.key]}
                      onChange={(e) =>
                        setDraft({
                          ...draft,
                          storage: {
                            ...draft.storage,
                            [field.key]: e.target.value,
                          },
                        })
                      }
                      className="flex-1 bg-desk-bg border border-desk-border px-2.5 py-1.5 text-xs font-mono text-desk-text outline-none focus:border-desk-accent"
                    />
                    <button
                      onClick={() => pickDirectory(field.key)}
                      className="flex items-center gap-1.5 px-3 py-1.5 text-xs bg-desk-raised hover:bg-desk-bg border border-desk-border text-desk-text shrink-0"
                    >
                      <FolderOpen className="w-3.5 h-3.5" />
                      <span>{t("common.chooseDir")}</span>
                    </button>
                  </div>
                </div>
              ))}

              {drives.length > 0 && (
                <div className="px-5 py-3 flex flex-wrap gap-2 bg-desk-bg/40">
                  {drives.map((d) => (
                    <span
                      key={d.letter}
                      className="text-[11px] font-mono px-2 py-0.5 bg-desk-bg border border-desk-border text-desk-muted"
                    >
                      {d.letter} {d.free_gb} GB{d.is_system_drive ? " (OS)" : ""}
                    </span>
                  ))}
                </div>
              )}
            </section>
          </div>
        )}

        {/* STREAMLINED GAME RULES & AUTOMATION */}
        {tab === "rules" && (
          <div className="space-y-5">
            {/* Compact automation switches */}
            <section className="bg-desk-panel border border-desk-border">
              <SettingRow label={isEn ? "Launch on Startup" : "开机自动启动"}>
                <input
                  type="checkbox"
                  checked={draft.automation.autostart}
                  onChange={(e) =>
                    setDraft({
                      ...draft,
                      automation: {
                        ...draft.automation,
                        autostart: e.target.checked,
                      },
                    })
                  }
                  className="w-4 h-4 accent-desk-accent"
                />
              </SettingRow>
              <SettingRow
                label={
                  isEn
                    ? "Destroy WebView2 When Closed"
                    : "关闭窗口时彻底销毁 WebView2"
                }
                hint={
                  isEn
                    ? "Keeps background RAM usage minimal"
                    : "退到托盘后释放全部界面内存"
                }
              >
                <input
                  type="checkbox"
                  checked={draft.automation.destroy_webview_on_close}
                  onChange={(e) =>
                    setDraft({
                      ...draft,
                      automation: {
                        ...draft.automation,
                        destroy_webview_on_close: e.target.checked,
                      },
                    })
                  }
                  className="w-4 h-4 accent-desk-accent"
                />
              </SettingRow>
              <SettingRow
                label={
                  isEn
                    ? "Auto-Detect Fullscreen Games"
                    : "自动识别全屏 / 无边框游戏"
                }
              >
                <input
                  type="checkbox"
                  checked={draft.automation.auto_detect_fullscreen_games}
                  onChange={(e) =>
                    setDraft({
                      ...draft,
                      automation: {
                        ...draft.automation,
                        auto_detect_fullscreen_games: e.target.checked,
                      },
                    })
                  }
                  className="w-4 h-4 accent-desk-accent"
                />
              </SettingRow>
            </section>

            {/* Primary rule-add bar: Drag & Drop Shortcut / .exe ONLY */}
            <section
              className={`border-2 border-dashed px-5 py-4 flex flex-col md:flex-row md:items-center justify-between gap-4 ${
                isDragOver
                  ? "border-desk-accent bg-desk-raised"
                  : "border-desk-borderStrong bg-desk-panel"
              }`}
            >
              <div className="flex items-center gap-3 min-w-0">
                <Upload className="w-5 h-5 text-desk-accent shrink-0" />
                <div className="min-w-0">
                  <div className="text-sm font-medium text-desk-text">
                    {t("rules.dropTitle")}
                  </div>
                  <div className="text-xs text-desk-dim mt-0.5">
                    {t("rules.dropHint")}
                  </div>
                </div>
              </div>
              <div className="flex items-center gap-2 shrink-0">
                <select
                  value={defaultRulePresetId}
                  onChange={(e) => setDefaultRulePresetId(e.target.value)}
                  className="bg-desk-bg border border-desk-border px-2.5 py-1.5 text-xs text-desk-text outline-none"
                  title={isEn ? "Default preset for added rules" : "新增规则默认音轨预设"}
                >
                  <option value="">{t("rules.followGlobal")}</option>
                  {draft.audio_presets.map((p) => (
                    <option key={p.id} value={p.id}>
                      {p.name}
                    </option>
                  ))}
                </select>
                <button
                  onClick={pickAppFile}
                  className="flex items-center gap-1.5 px-3 py-1.5 text-xs bg-desk-accent hover:bg-desk-accentHover text-white font-medium border border-desk-accent shrink-0"
                >
                  <FilePlus2 className="w-3.5 h-3.5" />
                  <span>{t("rules.pickFile")}</span>
                </button>
              </div>
            </section>

            {ruleNotice && (
              <div className="px-4 py-2 text-xs border border-desk-accent bg-desk-panel text-desk-text">
                {ruleNotice}
              </div>
            )}

            {/* Configured rules table with clean header + search */}
            <section className="bg-desk-panel border border-desk-border">
              <div className="px-5 py-3 border-b border-desk-border flex items-center justify-between gap-3 flex-wrap">
                <span className="text-xs font-medium text-desk-text">
                  {t("rules.configuredTitle")} ({draft.automation.game_rules.length})
                </span>
                <div className="flex items-center gap-1.5 bg-desk-bg border border-desk-border px-2.5 py-1">
                  <Search className="w-3.5 h-3.5 text-desk-dim" />
                  <input
                    value={ruleSearch}
                    onChange={(e) => setRuleSearch(e.target.value)}
                    placeholder={t("rules.searchPlaceholder")}
                    className="bg-transparent text-xs text-desk-text outline-none w-52"
                  />
                </div>
              </div>

              {visibleRules.length === 0 ? (
                <div className="px-5 py-8 text-center text-xs text-desk-dim">
                  {t("rules.empty")}
                </div>
              ) : (
                <div className="overflow-x-auto">
                  <table className="w-full text-xs text-left">
                    <thead className="bg-desk-bg/60 border-b border-desk-border text-[11px] text-desk-dim">
                      <tr>
                        <th className="py-2 pl-5 pr-2 font-medium w-8"></th>
                        <th className="py-2 px-2 font-medium">
                          {isEn ? "Name" : "名称"}
                        </th>
                        <th className="py-2 px-2 font-medium">
                          {isEn ? "Executable" : "进程"}
                        </th>
                        <th className="py-2 px-2 font-medium">
                          {isEn ? "Action" : "动作"}
                        </th>
                        <th className="py-2 px-2 font-medium">
                          {isEn ? "Target" : "目标"}
                        </th>
                        <th className="py-2 px-2 font-medium">
                          {isEn ? "Audio Preset" : "音轨预设"}
                        </th>
                        <th className="py-2 pl-2 pr-4 font-medium w-10"></th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-desk-border">
                      {visibleRules.map((rule) => (
                        <tr
                          key={rule.id}
                          className={rule.enabled ? "" : "opacity-50"}
                        >
                          <td className="py-2.5 pl-5 pr-2">
                            <input
                              type="checkbox"
                              checked={rule.enabled}
                              onChange={(e) =>
                                updateRule(rule.id, { enabled: e.target.checked })
                              }
                              className="accent-desk-accent"
                            />
                          </td>
                          <td className="py-2.5 px-2">
                            <input
                              value={rule.display_name}
                              onChange={(e) =>
                                updateRule(rule.id, {
                                  display_name: e.target.value,
                                })
                              }
                              className="w-36 bg-desk-bg border border-desk-border px-2 py-1 text-xs text-desk-text outline-none focus:border-desk-accent"
                            />
                          </td>
                          <td className="py-2.5 px-2 font-mono text-[11px] text-desk-dim max-w-[180px] truncate">
                            {rule.exe_name}
                          </td>
                          <td className="py-2.5 px-2">
                            <select
                              value={rule.action}
                              onChange={(e) =>
                                updateRule(rule.id, {
                                  action: e.target.value as GameRuleAction,
                                })
                              }
                              className="bg-desk-bg border border-desk-border px-2 py-1 text-xs text-desk-text outline-none"
                            >
                              <option value="replay">{t("rules.action.replay")}</option>
                              <option value="record">{t("rules.action.record")}</option>
                              <option value="both">{t("rules.action.both")}</option>
                              <option value="ignore">{t("rules.action.ignore")}</option>
                            </select>
                          </td>
                          <td className="py-2.5 px-2">
                            <select
                              value={rule.capture_target}
                              onChange={(e) =>
                                updateRule(rule.id, {
                                  capture_target: e.target
                                    .value as CaptureTargetKind,
                                })
                              }
                              className="bg-desk-bg border border-desk-border px-2 py-1 text-xs text-desk-text outline-none"
                            >
                              <option value="window">{t("rules.target.window")}</option>
                              <option value="monitor">{t("rules.target.monitor")}</option>
                            </select>
                          </td>
                          <td className="py-2.5 px-2">
                            <select
                              value={rule.audio_preset_id ?? ""}
                              onChange={(e) =>
                                updateRule(rule.id, {
                                  audio_preset_id: e.target.value || null,
                                })
                              }
                              className="bg-desk-bg border border-desk-border px-2 py-1 text-xs text-desk-text outline-none"
                            >
                              <option value="">{t("rules.followGlobal")}</option>
                              {draft.audio_presets.map((p) => (
                                <option key={p.id} value={p.id}>
                                  {p.name}
                                </option>
                              ))}
                            </select>
                          </td>
                          <td className="py-2.5 pl-2 pr-4 text-right">
                            <button
                              onClick={() => deleteRule(rule.id)}
                              className="p-1 text-desk-muted hover:text-desk-rec"
                              title={isEn ? "Delete rule" : "删除规则"}
                            >
                              <Trash2 className="w-3.5 h-3.5" />
                            </button>
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              )}
            </section>

            {/* Quick add from currently running apps */}
            <section className="bg-desk-panel border border-desk-border">
              <div className="px-5 py-3 border-b border-desk-border flex items-center justify-between">
                <span className="text-xs font-medium text-desk-text">
                  {t("rules.runningTitle")}
                </span>
                <button
                  onClick={refreshWindows}
                  className="flex items-center gap-1 text-[11px] text-desk-muted hover:text-desk-text"
                >
                  <RefreshCw className="w-3 h-3" />
                  <span>{t("common.refresh")}</span>
                </button>
              </div>
              <div className="max-h-56 overflow-y-auto divide-y divide-desk-border">
                {windows.map((w) => (
                  <div
                    key={`${w.pid}-${w.exe_name}`}
                    className="flex items-center justify-between gap-3 px-5 py-2 text-xs hover:bg-desk-raised/40"
                  >
                    <div className="min-w-0 flex items-center gap-3">
                      <span className="text-desk-text truncate max-w-md">
                        {w.title}
                      </span>
                      <span className="text-[11px] font-mono text-desk-dim shrink-0">
                        {w.exe_name}
                      </span>
                    </div>
                    <button
                      onClick={() => addRuleFromWindow(w)}
                      className="flex items-center gap-1 px-2.5 py-1 text-[11px] bg-desk-bg hover:bg-desk-raised border border-desk-border text-desk-text shrink-0"
                    >
                      <Plus className="w-3 h-3" />
                      <span>{t("common.add")}</span>
                    </button>
                  </div>
                ))}
              </div>
            </section>
          </div>
        )}

        {/* GLOBAL HOTKEYS */}
        {tab === "hotkeys" && (
          <div className="space-y-4">
            <section className="bg-desk-panel border border-desk-border">
              {(
                [
                  {
                    key: "save_replay",
                    label: isEn ? "Save Instant Replay" : "保存当前即时回放",
                    hint: isEn
                      ? "Instant save with no confirmation. Replay toggle has no hotkey by design."
                      : "直接保存无需二次确认；开启/暂停即时回放需在控制台或右下角托盘操作并二次确认",
                  },
                  {
                    key: "toggle_record",
                    label: isEn ? "Start / Stop Recording" : "开始 / 停止手动录制",
                  },
                  {
                    key: "screenshot",
                    label: isEn ? "Take Screenshot" : "无损截图",
                  },
                  {
                    key: "add_bookmark",
                    label: isEn ? "Add Highlight Bookmark" : "添加高光书签",
                  },
                  {
                    key: "toggle_mic_mute",
                    label: isEn ? "Mute / Unmute Mic" : "静音 / 恢复麦克风",
                  },
                  {
                    key: "toggle_window",
                    label: isEn ? "Show / Destroy UI Window" : "唤起 / 释放控制台界面",
                  },
                ] as const
              ).map((item) => (
                <SettingRow
                  key={item.key}
                  label={item.label}
                  hint={"hint" in item ? item.hint : undefined}
                >
                  <HotkeyRecorder
                    value={draft.hotkeys[item.key]}
                    isEn={isEn}
                    onChange={(combo) =>
                      setDraft({
                        ...draft,
                        hotkeys: {
                          ...draft.hotkeys,
                          [item.key]: combo,
                        },
                      })
                    }
                  />
                </SettingRow>
              ))}
            </section>
            <div className="flex justify-end">
              <button
                onClick={() =>
                  setDraft({
                    ...draft,
                    hotkeys: {
                      save_replay: "Alt+F10",
                      toggle_record: "Alt+F9",
                      screenshot: "Alt+F1",
                      add_bookmark: "Alt+F2",
                      toggle_window: "Alt+Z",
                      toggle_mic_mute: "Alt+M",
                    },
                  })
                }
                className="px-3 py-1.5 text-xs bg-desk-panel hover:bg-desk-raised border border-desk-border text-desk-muted hover:text-desk-text"
              >
                {isEn ? "Reset Default Hotkeys" : "恢复默认快捷键"}
              </button>
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
