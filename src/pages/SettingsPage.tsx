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

type SettingsTab = "video" | "audio" | "storage" | "rules";

interface SettingsPageProps {
  config: AppConfig;
  initialTab?: SettingsTab;
  encoderCaps: EncoderCapabilities;
  monitors: MonitorInfo[];
  onSave: (next: AppConfig) => Promise<void>;
}

export function SettingsPage({
  config,
  initialTab = "video",
  encoderCaps,
  monitors,
  onSave,
}: SettingsPageProps) {
  const { t } = useI18n();
  const [tab, setTab] = useState<SettingsTab>(initialTab);
  const [draft, setDraft] = useState<AppConfig>(config);
  const [drives, setDrives] = useState<DriveInfo[]>([]);
  const [windows, setWindows] = useState<RunningWindowInfo[]>([]);
  const [saving, setSaving] = useState(false);
  const [ruleSearch, setRuleSearch] = useState("");
  const [ruleNotice, setRuleNotice] = useState<string | null>(null);
  const [isDragOver, setIsDragOver] = useState(false);
  const [manualName, setManualName] = useState("");
  const [manualExe, setManualExe] = useState("");
  const [manualTitle, setManualTitle] = useState("");
  const [manualAction, setManualAction] = useState<GameRuleAction>("replay");
  const [manualTarget, setManualTarget] = useState<CaptureTargetKind>("window");
  const [manualPresetId, setManualPresetId] = useState<string>("game_only_no_mic");

  useEffect(() => {
    setDraft(config);
  }, [config]);

  useEffect(() => {
    setTab(initialTab);
  }, [initialTab]);

  useEffect(() => {
    api.getDrives().then(setDrives).catch(() => {});
    api.getRunningWindows().then(setWindows).catch(() => {});
  }, []);

  const appendRule = (rule: GameRule) => {
    setDraft((prev) => {
      const exists = prev.automation.game_rules.some(
        (r) =>
          r.exe_name.toLowerCase() === rule.exe_name.toLowerCase() &&
          (r.window_title_contains ?? "") === (rule.window_title_contains ?? "")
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
          action: manualAction,
          capture_target: manualTarget,
          audio_preset_id: manualPresetId || null,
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
  }, [manualAction, manualTarget, manualPresetId]);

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

  const handleManualAdd = () => {
    const exeRaw = manualExe.trim();
    if (!exeRaw) return;
    const exeName = exeRaw.toLowerCase().endsWith(".exe") ? exeRaw : `${exeRaw}.exe`;
    const displayName = manualName.trim() || exeName.replace(/\.exe$/i, "");
    appendRule({
      id: `rule-${Date.now()}`,
      display_name: displayName,
      exe_name: exeName,
      window_title_contains: manualTitle.trim() || null,
      enabled: true,
      action: manualAction,
      capture_target: manualTarget,
      audio_preset_id: manualPresetId || null,
      audio_override: null,
      video_override: null,
    });
    setManualName("");
    setManualExe("");
    setManualTitle("");
  };

  const refreshWindows = () => {
    api.getRunningWindows().then(setWindows).catch(() => {});
  };

  const handleSave = async () => {
    setSaving(true);
    try {
      await onSave(draft);
    } finally {
      setSaving(false);
    }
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

  const addRuleFromWindow = (win: RunningWindowInfo) => {
    const displayName = win.exe_name.replace(/\.exe$/i, "");
    appendRule({
      id: `rule-${Date.now()}`,
      display_name: displayName,
      exe_name: win.exe_name,
      window_title_contains: null,
      enabled: true,
      action: manualAction,
      capture_target: manualTarget,
      audio_preset_id: manualPresetId || null,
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

  const isCPath = (p: string) => /^[cC]:/.test(p.trim());

  const tabs: { id: SettingsTab; label: string }[] = [
    { id: "video", label: t("settings.tab.video") },
    { id: "audio", label: t("settings.tab.audio") },
    { id: "storage", label: t("settings.tab.storage") },
    { id: "rules", label: t("settings.tab.rules") },
  ];

  return (
    <div className="p-6 space-y-5 max-w-5xl">
      <div className="flex items-center justify-between border-b border-desk-border pb-3 gap-4">
        <h1 className="text-lg font-semibold text-desk-text">{t("settings.title")}</h1>
        <div className="flex items-center gap-2.5">
          <label className="flex items-center gap-2 text-xs text-desk-muted">
            <span>{t("settings.language")}</span>
            <select
              value={draft.language}
              onChange={(e) => {
                const next = { ...draft, language: e.target.value };
                setDraft(next);
                onSave(next).catch(() => {});
              }}
              className="bg-desk-bg border border-desk-border px-2 py-1 text-xs text-desk-text"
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

      {/* Tabs */}
      <div className="flex gap-1 border-b border-desk-border">
        {tabs.map((t) => (
          <button
            key={t.id}
            onClick={() => setTab(t.id)}
            className={`px-3.5 py-2 text-xs border-b-2 ${
              tab === t.id
                ? "border-desk-accent text-desk-text font-medium"
                : "border-transparent text-desk-muted hover:text-desk-text"
            }`}
          >
            {t.label}
          </button>
        ))}
      </div>

      {/* VIDEO & MONITORS */}
      {tab === "video" && (
        <div className="space-y-4">
          <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
            <div className="bg-desk-panel border border-desk-border p-4 space-y-3">
              <label className="block text-xs text-desk-muted">
                目标显示器
                <select
                  value={draft.video.target_monitor_id}
                  onChange={(e) =>
                    setDraft({
                      ...draft,
                      video: { ...draft.video, target_monitor_id: e.target.value },
                    })
                  }
                  className="mt-1.5 w-full bg-desk-bg border border-desk-border px-2.5 py-2 text-xs text-desk-text"
                >
                  {monitors.map((m) => (
                    <option key={m.id} value={m.id}>
                      {m.name} {m.adapter_hint ? `— ${m.adapter_hint}` : ""}
                    </option>
                  ))}
                  {monitors.length === 0 && (
                    <option value="primary">主显示器</option>
                  )}
                </select>
              </label>

              <div className="grid grid-cols-2 gap-3">
                <label className="block text-xs text-desk-muted">
                  分辨率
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
                    className="mt-1.5 w-full bg-desk-bg border border-desk-border px-2.5 py-2 text-xs text-desk-text"
                  >
                    <option value="p720">1280×720 (720p)</option>
                    <option value="p1080">1920×1080 (1080p)</option>
                    <option value="p1440">2560×1440 (2K)</option>
                    <option value="p2160">3840×2160 (4K)</option>
                  </select>
                </label>

                <label className="block text-xs text-desk-muted">
                  帧率
                  <select
                    value={draft.video.fps}
                    onChange={(e) =>
                      setDraft({
                        ...draft,
                        video: { ...draft.video, fps: Number(e.target.value) },
                      })
                    }
                    className="mt-1.5 w-full bg-desk-bg border border-desk-border px-2.5 py-2 text-xs text-desk-text"
                  >
                    <option value={30}>30 fps</option>
                    <option value={60}>60 fps</option>
                    <option value={120}>120 fps</option>
                  </select>
                </label>
              </div>

              <div className="grid grid-cols-2 gap-3">
                <label className="block text-xs text-desk-muted">
                  视频容器格式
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
                    className="mt-1.5 w-full bg-desk-bg border border-desk-border px-2.5 py-2 text-xs text-desk-text"
                  >
                    <option value="mp4">MP4（剪辑通用）</option>
                    <option value="mkv">MKV（防断电损坏）</option>
                  </select>
                </label>

                <label className="block text-xs text-desk-muted">
                  硬件编码格式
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
                    className="mt-1.5 w-full bg-desk-bg border border-desk-border px-2.5 py-2 text-xs text-desk-text"
                  >
                    <option value="h264">H.264 (AVC)</option>
                    <option value="hevc" disabled={!encoderCaps.hevc}>
                      H.265 (HEVC){!encoderCaps.hevc ? " — 本机不支持" : ""}
                    </option>
                    <option value="av1" disabled={!encoderCaps.av1}>
                      AV1{!encoderCaps.av1 ? " — 本机显卡不支持" : ""}
                    </option>
                  </select>
                </label>
              </div>

              <label className="block text-xs text-desk-muted">
                目标码率（{Math.round(draft.video.bitrate_kbps / 1000)} Mbps）
                <input
                  type="range"
                  min={4000}
                  max={80000}
                  step={1000}
                  value={draft.video.bitrate_kbps}
                  onChange={(e) =>
                    setDraft({
                      ...draft,
                      video: { ...draft.video, bitrate_kbps: Number(e.target.value) },
                    })
                  }
                  className="mt-2 w-full accent-desk-accent"
                />
              </label>
            </div>

            <div className="bg-desk-panel border border-desk-border p-4 space-y-2.5">
              <div className="text-xs font-medium text-desk-text">
                本机显卡与硬件编码探测
              </div>
              <div className="text-xs font-mono text-desk-accent">
                首选后端：{encoderCaps.preferred_backend}
              </div>
              <div className="space-y-1.5 pt-1">
                {encoderCaps.adapters.map((a, i) => (
                  <div
                    key={`${a.name}-${i}`}
                    className="flex justify-between text-xs border-t border-desk-border pt-1.5 text-desk-muted"
                  >
                    <span className="truncate">{a.name}</span>
                    <span className="font-mono shrink-0 ml-2">
                      {a.dedicated_vram_mb > 0
                        ? `${a.dedicated_vram_mb} MB`
                        : "共享"}
                    </span>
                  </div>
                ))}
              </div>
            </div>
          </div>
        </div>
      )}

      {/* AUDIO SEPARATION MATRIX */}
      {tab === "audio" && (
        <div className="bg-desk-panel border border-desk-border p-4 space-y-4">
          <p className="text-xs text-desk-muted">
            选择「独立文件」时，对应音轨不会混入视频文件，而是单独保存为同名标准音频文件，方便后期剪辑自由添加或关闭。
          </p>

          <div className="space-y-2">
            {(
              [
                { key: "game", label: "游戏进程内声音", desc: "仅捕获目标游戏，过滤音乐/浏览器" },
                { key: "system", label: "系统总声音", desc: "桌面所有播放输出" },
                { key: "mic", label: "麦克风输入", desc: "人声独立轨，预览页可动态开关" },
              ] as const
            ).map((row) => (
              <div
                key={row.key}
                className="flex items-center justify-between gap-4 border border-desk-border bg-desk-bg px-3.5 py-3"
              >
                <div>
                  <div className="text-sm text-desk-text">{row.label}</div>
                  <div className="text-[11px] text-desk-dim">{row.desc}</div>
                </div>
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
                  className="bg-desk-panel border border-desk-border px-2.5 py-1.5 text-xs text-desk-text"
                >
                  <option value="off">关闭（不录制）</option>
                  <option value="embed">内嵌进视频</option>
                  <option value="separate">仅导出独立文件</option>
                  <option value="both">内嵌 + 独立文件</option>
                </select>
              </div>
            ))}
          </div>

          <label className="block text-xs text-desk-muted max-w-xs">
            独立伴生音频输出格式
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
              className="mt-1.5 w-full bg-desk-bg border border-desk-border px-2.5 py-2 text-xs text-desk-text"
            >
              <option value="wav">WAV（无损 PCM，剪辑兼容性最好）</option>
              <option value="flac">FLAC（无损压缩，省空间）</option>
              <option value="aac">AAC（有损轻量）</option>
            </select>
          </label>
        </div>
      )}

      {/* REPLAY & STORAGE */}
      {tab === "storage" && (
        <div className="space-y-4">
          <div className="bg-desk-panel border border-desk-border p-4 space-y-4">
            <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
              <label className="block text-xs text-desk-muted">
                即时回放最大时长（{Math.round(draft.replay.duration_seconds / 60)} 分钟 / 最高 120 分钟）
                <input
                  type="range"
                  min={30}
                  max={7200}
                  step={30}
                  value={draft.replay.duration_seconds}
                  onChange={(e) =>
                    setDraft({
                      ...draft,
                      replay: {
                        ...draft.replay,
                        duration_seconds: Number(e.target.value),
                      },
                    })
                  }
                  className="mt-2 w-full accent-desk-accent"
                />
              </label>

              <label className="block text-xs text-desk-muted">
                内存热缓冲上限（{draft.replay.ram_budget_mb} MB）
                <input
                  type="range"
                  min={128}
                  max={2048}
                  step={64}
                  value={draft.replay.ram_budget_mb}
                  onChange={(e) =>
                    setDraft({
                      ...draft,
                      replay: {
                        ...draft.replay,
                        ram_budget_mb: Number(e.target.value),
                      },
                    })
                  }
                  className="mt-2 w-full accent-desk-accent"
                />
              </label>
            </div>

            <label className="flex items-center gap-2 text-xs text-desk-text">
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
              />
              <span>启用智能双模式：超出内存预算时自动溢写到下方缓存目录（支持 1~2 小时超长回放）</span>
            </label>
          </div>

          <div className="bg-desk-panel border border-desk-border p-4 space-y-3">
            {(
              [
                { key: "output_dir", label: "录像与截图输出目录" },
                { key: "cache_dir", label: "回放临时缓存目录" },
              ] as const
            ).map((field) => (
              <div key={field.key} className="space-y-1">
                <span className="text-xs text-desk-muted">{field.label}</span>
                <div className="flex gap-2">
                  <input
                    value={draft.storage[field.key]}
                    onChange={(e) =>
                      setDraft({
                        ...draft,
                        storage: { ...draft.storage, [field.key]: e.target.value },
                      })
                    }
                    className="flex-1 bg-desk-bg border border-desk-border px-2.5 py-2 text-xs font-mono text-desk-text"
                  />
                  <button
                    onClick={() => pickDirectory(field.key)}
                    className="flex items-center gap-1.5 px-3 py-2 text-xs bg-desk-raised hover:bg-desk-bg border border-desk-border text-desk-text shrink-0"
                  >
                    <FolderOpen className="w-3.5 h-3.5" />
                    <span>选择目录</span>
                  </button>
                </div>
                {isCPath(draft.storage[field.key]) && (
                  <p className="flex items-center gap-1.5 text-[11px] text-desk-warn">
                    <AlertTriangle className="w-3 h-3" />
                    <span>当前位于 C 盘（系统盘），建议改用剩余空间更大的非系统盘。</span>
                  </p>
                )}
              </div>
            ))}

            {drives.length > 0 && (
              <div className="pt-2 border-t border-desk-border">
                <div className="text-[11px] text-desk-dim mb-1.5">可用磁盘空间</div>
                <div className="flex flex-wrap gap-2">
                  {drives.map((d) => (
                    <span
                      key={d.letter}
                      className="text-[11px] font-mono px-2 py-1 bg-desk-bg border border-desk-border text-desk-muted"
                    >
                      {d.letter} 剩余 {d.free_gb} GB
                      {d.is_system_drive ? " (系统盘)" : ""}
                    </span>
                  ))}
                </div>
              </div>
            )}
          </div>
        </div>
      )}

      {/* PER-GAME RULES & AUTOMATION */}
      {tab === "rules" && (
        <div className="space-y-4">
          <div className="bg-desk-panel border border-desk-border p-4 grid grid-cols-1 md:grid-cols-2 gap-3">
            <label className="flex items-center gap-2 text-xs text-desk-text">
              <input
                type="checkbox"
                checked={draft.automation.autostart}
                onChange={(e) =>
                  setDraft({
                    ...draft,
                    automation: { ...draft.automation, autostart: e.target.checked },
                  })
                }
              />
              <span>开机自动启动</span>
            </label>
            <label className="flex items-center gap-2 text-xs text-desk-text">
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
              />
              <span>关闭窗口时彻底销毁 WebView2（极限省内存）</span>
            </label>
            <label className="flex items-center gap-2 text-xs text-desk-text">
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
              />
              <span>自动识别全屏/无边框游戏</span>
            </label>
          </div>

          {/* Drag & drop .exe / .lnk shortcut zone */}
          <div
            className={`border-2 border-dashed p-5 flex items-center justify-between gap-4 ${
              isDragOver
                ? "border-desk-accent bg-desk-raised"
                : "border-desk-border bg-desk-panel"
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
            <button
              onClick={pickAppFile}
              className="flex items-center gap-1.5 px-3 py-2 text-xs bg-desk-raised hover:bg-desk-bg border border-desk-borderStrong text-desk-text shrink-0"
            >
              <FilePlus2 className="w-3.5 h-3.5" />
              <span>{t("rules.pickFile")}</span>
            </button>
          </div>

          {ruleNotice && (
            <div className="px-3.5 py-2 text-xs border border-desk-accent bg-desk-panel text-desk-text">
              {ruleNotice}
            </div>
          )}

          {/* Manual add rule form */}
          <div className="bg-desk-panel border border-desk-border p-4 space-y-3">
            <div className="text-xs font-medium text-desk-text">
              {t("rules.manualTitle")}
            </div>
            <div className="grid grid-cols-1 md:grid-cols-12 gap-2">
              <input
                value={manualName}
                onChange={(e) => setManualName(e.target.value)}
                placeholder={t("rules.namePlaceholder")}
                className="md:col-span-3 bg-desk-bg border border-desk-border px-2.5 py-1.5 text-xs text-desk-text"
              />
              <input
                value={manualExe}
                onChange={(e) => setManualExe(e.target.value)}
                placeholder={t("rules.exePlaceholder")}
                className="md:col-span-3 bg-desk-bg border border-desk-border px-2.5 py-1.5 text-xs font-mono text-desk-text"
              />
              <input
                value={manualTitle}
                onChange={(e) => setManualTitle(e.target.value)}
                placeholder={t("rules.titlePlaceholder")}
                className="md:col-span-2 bg-desk-bg border border-desk-border px-2.5 py-1.5 text-xs text-desk-text"
              />
              <select
                value={manualAction}
                onChange={(e) => setManualAction(e.target.value as GameRuleAction)}
                className="md:col-span-2 bg-desk-bg border border-desk-border px-2 py-1.5 text-xs text-desk-text"
              >
                <option value="replay">{t("rules.action.replay")}</option>
                <option value="record">{t("rules.action.record")}</option>
                <option value="both">{t("rules.action.both")}</option>
                <option value="ignore">{t("rules.action.ignore")}</option>
              </select>
              <select
                value={manualTarget}
                onChange={(e) => setManualTarget(e.target.value as CaptureTargetKind)}
                className="md:col-span-2 bg-desk-bg border border-desk-border px-2 py-1.5 text-xs text-desk-text"
              >
                <option value="window">{t("rules.target.window")}</option>
                <option value="monitor">{t("rules.target.monitor")}</option>
              </select>
            </div>
            <div className="flex items-center justify-between gap-2">
              <select
                value={manualPresetId}
                onChange={(e) => setManualPresetId(e.target.value)}
                className="bg-desk-bg border border-desk-border px-2.5 py-1.5 text-xs text-desk-text min-w-[220px]"
              >
                <option value="">{t("rules.followGlobal")}</option>
                {draft.audio_presets.map((p) => (
                  <option key={p.id} value={p.id}>
                    {p.name}
                  </option>
                ))}
              </select>
              <button
                onClick={handleManualAdd}
                disabled={!manualExe.trim()}
                className="flex items-center gap-1.5 px-3.5 py-1.5 text-xs bg-desk-accent hover:bg-desk-accentHover disabled:opacity-40 text-white font-medium border border-desk-accent"
              >
                <Plus className="w-3.5 h-3.5" />
                <span>{t("common.add")}</span>
              </button>
            </div>
          </div>

          {/* Configured game rules + search */}
          <div className="bg-desk-panel border border-desk-border p-4 space-y-3">
            <div className="flex items-center justify-between gap-3 flex-wrap">
              <div className="text-xs font-medium text-desk-text">
                {t("rules.configuredTitle")} ({draft.automation.game_rules.length})
              </div>
              <div className="flex items-center gap-1.5 bg-desk-bg border border-desk-border px-2 py-1">
                <Search className="w-3.5 h-3.5 text-desk-dim" />
                <input
                  value={ruleSearch}
                  onChange={(e) => setRuleSearch(e.target.value)}
                  placeholder={t("rules.searchPlaceholder")}
                  className="bg-transparent text-xs text-desk-text outline-none w-52"
                />
              </div>
            </div>
            {(() => {
              const q = ruleSearch.trim().toLowerCase();
              const visibleRules = q
                ? draft.automation.game_rules.filter(
                    (r) =>
                      r.display_name.toLowerCase().includes(q) ||
                      r.exe_name.toLowerCase().includes(q) ||
                      (r.window_title_contains ?? "").toLowerCase().includes(q)
                  )
                : draft.automation.game_rules;
              if (visibleRules.length === 0) {
                return <p className="text-xs text-desk-dim">{t("rules.empty")}</p>;
              }
              return (
                <div className="space-y-2">
                  {visibleRules.map((rule) => (
                    <div
                      key={rule.id}
                      className={`grid grid-cols-1 md:grid-cols-12 gap-2 items-center bg-desk-bg border border-desk-border p-2.5 ${
                        rule.enabled ? "" : "opacity-55"
                      }`}
                    >
                      <div className="md:col-span-3 flex items-center gap-2">
                        <input
                          type="checkbox"
                          checked={rule.enabled}
                          onChange={(e) =>
                            updateRule(rule.id, { enabled: e.target.checked })
                          }
                        />
                        <input
                          value={rule.display_name}
                          onChange={(e) =>
                            updateRule(rule.id, { display_name: e.target.value })
                          }
                          className="w-full bg-desk-panel border border-desk-border px-2 py-1 text-xs text-desk-text"
                        />
                      </div>
                      <span className="md:col-span-2 text-[11px] font-mono text-desk-dim truncate">
                        {rule.exe_name}
                      </span>
                      <select
                        value={rule.action}
                        onChange={(e) =>
                          updateRule(rule.id, {
                            action: e.target.value as GameRuleAction,
                          })
                        }
                        className="md:col-span-2 bg-desk-panel border border-desk-border px-2 py-1 text-xs text-desk-text"
                      >
                        <option value="replay">{t("rules.action.replay")}</option>
                        <option value="record">{t("rules.action.record")}</option>
                        <option value="both">{t("rules.action.both")}</option>
                        <option value="ignore">{t("rules.action.ignore")}</option>
                      </select>
                      <select
                        value={rule.capture_target}
                        onChange={(e) =>
                          updateRule(rule.id, {
                            capture_target: e.target.value as CaptureTargetKind,
                          })
                        }
                        className="md:col-span-2 bg-desk-panel border border-desk-border px-2 py-1 text-xs text-desk-text"
                      >
                        <option value="window">{t("rules.target.window")}</option>
                        <option value="monitor">{t("rules.target.monitor")}</option>
                      </select>
                      <select
                        value={rule.audio_preset_id ?? ""}
                        onChange={(e) =>
                          updateRule(rule.id, {
                            audio_preset_id: e.target.value || null,
                          })
                        }
                        className="md:col-span-2 bg-desk-panel border border-desk-border px-2 py-1 text-xs text-desk-text"
                      >
                        <option value="">{t("rules.followGlobal")}</option>
                        {draft.audio_presets.map((p) => (
                          <option key={p.id} value={p.id}>
                            {p.name}
                          </option>
                        ))}
                      </select>
                      <button
                        onClick={() => deleteRule(rule.id)}
                        className="md:col-span-1 flex justify-center p-1.5 text-desk-muted hover:text-desk-rec"
                        title="删除规则"
                      >
                        <Trash2 className="w-3.5 h-3.5" />
                      </button>
                    </div>
                  ))}
                </div>
              );
            })()}
          </div>

          {/* Quick add from running windows */}
          <div className="bg-desk-panel border border-desk-border p-4 space-y-2.5">
            <div className="flex items-center justify-between">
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
            <div className="max-h-56 overflow-y-auto space-y-1">
              {windows.map((w) => (
                <div
                  key={`${w.pid}-${w.exe_name}`}
                  className="flex items-center justify-between gap-2 px-2.5 py-1.5 bg-desk-bg border border-desk-border text-xs"
                >
                  <div className="min-w-0">
                    <span className="text-desk-text truncate block">
                      {w.title}
                    </span>
                    <span className="text-[11px] font-mono text-desk-dim">
                      {w.exe_name}
                      {w.is_fullscreen_like ? " · 全屏" : ""}
                    </span>
                  </div>
                  <button
                    onClick={() => addRuleFromWindow(w)}
                    className="flex items-center gap-1 px-2 py-1 text-[11px] bg-desk-panel hover:bg-desk-raised border border-desk-border text-desk-text shrink-0"
                  >
                    <Plus className="w-3 h-3" />
                    <span>添加</span>
                  </button>
                </div>
              ))}
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
