import {
  AlertTriangle,
  Film,
  Gamepad2,
  HardDrive,
  LayoutDashboard,
  Minimize2,
  Monitor,
  Settings,
} from "lucide-react";
import { useI18n } from "../i18n";
import type { AppConfig, ClipMetadata, SessionMode } from "../types/ipc";

export type NavTarget =
  | { kind: "dashboard" }
  | {
      kind: "settings";
      tab?: "video" | "audio" | "storage" | "rules" | "hotkeys" | "appearance";
    }
  | { kind: "library"; gameFilter: string | null };

interface SidebarProps {
  nav: NavTarget;
  onSelect: (next: NavTarget) => void;
  config: AppConfig;
  clips: ClipMetadata[];
  activeGameName: string;
  mode: SessionMode;
  freeGb: number;
  lowDiskWarning: boolean;
  estimatedMinutes: number;
  onMinimizeDestroy: () => void;
}

export function Sidebar({
  nav,
  onSelect,
  config,
  clips,
  activeGameName,
  mode,
  freeGb,
  lowDiskWarning,
  estimatedMinutes,
  onMinimizeDestroy,
}: SidebarProps) {
  const { t, locale } = useI18n();
  const isEn = locale === "en-US";
  // Merge configured game rules + games discovered from existing clips
  const gameCounts = new Map<string, number>();
  for (const clip of clips) {
    gameCounts.set(clip.game_name, (gameCounts.get(clip.game_name) ?? 0) + 1);
  }

  const gameNames = new Set<string>();
  gameNames.add("桌面");
  for (const rule of config.automation.game_rules) {
    gameNames.add(rule.display_name);
  }
  for (const name of gameCounts.keys()) {
    gameNames.add(name);
  }

  const sortedGames = Array.from(gameNames).sort((a, b) => {
    if (a === "桌面") return -1;
    if (b === "桌面") return 1;
    return a.localeCompare(b, "zh-CN");
  });

  const isNavActive = (check: NavTarget) => {
    if (nav.kind !== check.kind) return false;
    if (nav.kind === "library" && check.kind === "library") {
      return nav.gameFilter === check.gameFilter;
    }
    return true;
  };

  const presetNameForGame = (name: string) => {
    const rule = config.automation.game_rules.find((r) => r.display_name === name);
    if (!rule) return null;
    if (rule.audio_override) return "自定义音轨";
    const preset = config.audio_presets.find((p) => p.id === rule.audio_preset_id);
    return preset?.name ?? null;
  };

  const isRunning = mode !== "idle";

  return (
    <aside className="w-60 shrink-0 bg-desk-sidebar border-r border-desk-border flex flex-col h-screen">
      {/* Header */}
      <div className="px-4 py-3.5 border-b border-desk-border flex items-center justify-between">
        <div className="flex items-center gap-2.5 min-w-0">
          <div
            className={`w-2.5 h-2.5 shrink-0 ${
              isRunning ? "bg-desk-rec" : "bg-desk-dim"
            }`}
          />
          <span className="font-semibold text-sm tracking-tight text-desk-text truncate">
            LoveOp Replay
          </span>
        </div>
        <span className="text-[11px] font-mono text-desk-dim">v0.1</span>
      </div>

      {/* Primary navigation */}
      <nav className="p-2 space-y-0.5 border-b border-desk-border">
        <button
          onClick={() => onSelect({ kind: "dashboard" })}
          className={`w-full flex items-center gap-2.5 px-2.5 py-2 text-sm text-left border ${
            isNavActive({ kind: "dashboard" })
              ? "bg-desk-raised border-desk-borderStrong text-desk-text font-medium"
              : "border-transparent text-desk-muted hover:bg-desk-panel hover:text-desk-text"
          }`}
        >
          <LayoutDashboard className="w-4 h-4 shrink-0" />
          <span>{t("nav.dashboard")}</span>
        </button>

        <button
          onClick={() => onSelect({ kind: "library", gameFilter: null })}
          className={`w-full flex items-center justify-between px-2.5 py-2 text-sm text-left border ${
            isNavActive({ kind: "library", gameFilter: null })
              ? "bg-desk-raised border-desk-borderStrong text-desk-text font-medium"
              : "border-transparent text-desk-muted hover:bg-desk-panel hover:text-desk-text"
          }`}
        >
          <span className="flex items-center gap-2.5">
            <Film className="w-4 h-4 shrink-0" />
            <span>{t("nav.allClips")}</span>
          </span>
          <span className="text-xs font-mono text-desk-dim">{clips.length}</span>
        </button>

        <button
          onClick={() => onSelect({ kind: "settings", tab: "video" })}
          className={`w-full flex items-center gap-2.5 px-2.5 py-2 text-sm text-left border ${
            nav.kind === "settings"
              ? "bg-desk-raised border-desk-borderStrong text-desk-text font-medium"
              : "border-transparent text-desk-muted hover:bg-desk-panel hover:text-desk-text"
          }`}
        >
          <Settings className="w-4 h-4 shrink-0" />
          <span>{t("nav.settings")}</span>
        </button>
      </nav>

      {/* Games & apps section */}
      <div className="px-3 pt-3 pb-1.5 flex items-center justify-between">
        <span className="text-[11px] font-medium uppercase tracking-wider text-desk-dim">
          {t("nav.gamesGroup")}
        </span>
        <button
          onClick={() => onSelect({ kind: "settings", tab: "rules" })}
          className="text-[11px] text-desk-accent hover:underline"
        >
          {t("nav.manageRules")}
        </button>
      </div>

      <div className="flex-1 overflow-y-auto px-2 pb-2 space-y-0.5">
        {sortedGames.map((name) => {
          const count = gameCounts.get(name) ?? 0;
          const presetLabel = presetNameForGame(name);
          const active =
            nav.kind === "library" && nav.gameFilter === name;
          const isCurrentTarget = activeGameName === name;

          return (
            <button
              key={name}
              onClick={() => onSelect({ kind: "library", gameFilter: name })}
              className={`w-full flex flex-col px-2.5 py-2 text-left border ${
                active
                  ? "bg-desk-raised border-desk-borderStrong text-desk-text"
                  : "border-transparent text-desk-muted hover:bg-desk-panel hover:text-desk-text"
              }`}
            >
              <div className="flex items-center justify-between gap-2 w-full">
                <span className="flex items-center gap-2 min-w-0">
                  {name === "桌面" ? (
                    <Monitor className="w-3.5 h-3.5 shrink-0" />
                  ) : (
                    <Gamepad2 className="w-3.5 h-3.5 shrink-0" />
                  )}
                  <span className="text-sm truncate">
                    {name === "桌面" ? t("nav.desktop") : name}
                  </span>
                  {isCurrentTarget && (
                    <span
                      title="当前目标"
                      className="w-1.5 h-1.5 bg-desk-ok shrink-0"
                    />
                  )}
                </span>
                <span className="text-xs font-mono text-desk-dim shrink-0">
                  {count}
                </span>
              </div>
              {presetLabel && (
                <span className="text-[11px] text-desk-dim pl-5.5 mt-0.5 truncate">
                  {presetLabel}
                </span>
              )}
            </button>
          );
        })}
      </div>

      {/* Footer: disk health + release WebView2 */}
      <div className="p-2 border-t border-desk-border space-y-2">
        {freeGb > 0 && (
          <div
            className={`px-2.5 py-2 border text-[11px] font-mono space-y-1 ${
              lowDiskWarning
                ? "bg-desk-panel border-desk-warn text-desk-warn"
                : "bg-desk-panel border-desk-border text-desk-muted"
            }`}
          >
            <div className="flex items-center justify-between gap-2">
              <span className="flex items-center gap-1.5">
                {lowDiskWarning ? (
                  <AlertTriangle className="w-3 h-3 shrink-0" />
                ) : (
                  <HardDrive className="w-3 h-3 shrink-0 text-desk-dim" />
                )}
                <span>{freeGb.toFixed(1)} GB</span>
              </span>
              <span className="text-desk-dim">
                {estimatedMinutes > 0
                  ? isEn
                    ? `~${estimatedMinutes}m`
                    : `约 ${estimatedMinutes}m`
                  : ""}
              </span>
            </div>
            {lowDiskWarning && (
              <div className="text-[10px] leading-tight">
                {isEn
                  ? "Low space (warn only — never auto-deletes)"
                  : "剩余空间较低（仅提醒，不自动删）"}
              </div>
            )}
          </div>
        )}
        <button
          onClick={onMinimizeDestroy}
          className="w-full flex items-center justify-center gap-2 px-2.5 py-2 text-xs text-desk-muted bg-desk-panel hover:bg-desk-raised hover:text-desk-text border border-desk-border"
        >
          <Minimize2 className="w-3.5 h-3.5" />
          <span>{t("nav.minimizeDestroy")}</span>
        </button>
      </div>
    </aside>
  );
}
