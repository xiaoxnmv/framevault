import { useEffect, useState } from "react";
import { api } from "./api/client";
import { Sidebar, type NavTarget } from "./components/Sidebar";
import { I18nProvider, normalizeLocale } from "./i18n";
import { DashboardPage } from "./pages/DashboardPage";
import { LibraryPage } from "./pages/LibraryPage";
import { PreviewPage } from "./pages/PreviewPage";
import { SettingsPage } from "./pages/SettingsPage";
import type {
  AppConfig,
  AudioPreset,
  ClipMetadata,
  RuntimeSnapshot,
} from "./types/ipc";

export function App() {
  const [config, setConfig] = useState<AppConfig | null>(null);
  const [snapshot, setSnapshot] = useState<RuntimeSnapshot | null>(null);
  const [clips, setClips] = useState<ClipMetadata[]>([]);
  const [nav, setNav] = useState<NavTarget>({ kind: "dashboard" });
  const [previewClip, setPreviewClip] = useState<ClipMetadata | null>(null);

  const refreshAll = async () => {
    const [cfg, snap, list] = await Promise.all([
      api.getConfig(),
      api.getSnapshot(),
      api.listClips(),
    ]);
    setConfig(cfg);
    setSnapshot(snap);
    setClips(list);
  };

  useEffect(() => {
    refreshAll().catch(console.error);
    const timer = window.setInterval(() => {
      api.getSnapshot().then(setSnapshot).catch(() => {});
    }, 500);
    return () => window.clearInterval(timer);
  }, []);

  // Apply DaVinci Warm Amber theme, density, corner style, font scale, and custom accent hex.
  useEffect(() => {
    if (!config) return;
    const root = document.documentElement;
    root.setAttribute("data-theme", config.appearance.theme);
    root.setAttribute("data-density", config.appearance.density);
    root.setAttribute("data-corners", config.appearance.corners);
    root.setAttribute("data-font-scale", String(config.appearance.font_scale_pct));
    const hex = config.appearance.custom_accent_hex?.trim();
    if (hex && /^#[0-9a-fA-F]{6}$/.test(hex)) {
      root.style.setProperty("--desk-accent", hex);
      root.style.setProperty("--desk-accent-hover", hex);
    } else {
      root.style.removeProperty("--desk-accent");
      root.style.removeProperty("--desk-accent-hover");
    }
  }, [config?.appearance]);

  if (!config || !snapshot) {
    return (
      <div className="h-screen bg-desk-bg text-desk-muted flex items-center justify-center text-xs font-mono">
        正在加载 LoveOp Replay...
      </div>
    );
  }

  const handleSaveConfig = async (next: AppConfig) => {
    const saved = await api.updateConfig(next);
    setConfig(saved);
    setSnapshot(await api.getSnapshot());
  };

  const handleApplyPreset = async (preset: AudioPreset) => {
    await handleSaveConfig({ ...config, audio: { ...preset.routing } });
  };

  const handleDeleteClip = async (clip: ClipMetadata) => {
    await api.deleteClip(clip.id);
    if (previewClip?.id === clip.id) {
      setPreviewClip(null);
    }
    setClips(await api.listClips());
  };

  return (
    <I18nProvider locale={normalizeLocale(config.language)}>
    <div className="flex h-screen bg-desk-bg text-desk-text overflow-hidden">
      <Sidebar
        nav={nav}
        onSelect={(next) => {
          setPreviewClip(null);
          setNav(next);
        }}
        config={config}
        clips={clips}
        activeGameName={snapshot.active_game_name}
        mode={snapshot.mode}
        freeGb={snapshot.output_drive_free_gb}
        lowDiskWarning={snapshot.low_disk_warning}
        estimatedMinutes={snapshot.estimated_record_minutes}
        onMinimizeDestroy={() => api.minimizeToTrayDestroyWebview()}
      />

      <main className="flex-1 overflow-y-auto bg-desk-bg">
        <div
          key={
            previewClip
              ? `preview-${previewClip.id}`
              : nav.kind === "library"
                ? `lib-${nav.gameFilter ?? "all"}`
                : nav.kind === "settings"
                  ? `settings-${nav.tab ?? "video"}`
                  : "dashboard"
          }
          className="desk-view-enter min-h-full"
        >
        {previewClip ? (
          <PreviewPage
            clip={previewClip}
            onBack={() => setPreviewClip(null)}
            onReveal={(path) => api.revealPath(path)}
            onTrimmed={async () => {
              setClips(await api.listClips());
            }}
            onUpdated={async (updated) => {
              setPreviewClip(updated);
              setClips(await api.listClips());
            }}
          />
        ) : nav.kind === "dashboard" ? (
          <DashboardPage
            config={config}
            snapshot={snapshot}
            onToggleReplay={async (enabled) => {
              setSnapshot(await api.toggleReplay(enabled));
              setClips(await api.listClips());
            }}
            onSaveReplayDuration={async (secs) => {
              await api.saveReplayDuration(secs).catch(() => {});
              setSnapshot(await api.getSnapshot());
              setClips(await api.listClips());
            }}
            onToggleRecord={async () => {
              setSnapshot(await api.toggleRecording());
              setClips(await api.listClips());
            }}
            onToggleMicMute={async () => setSnapshot(await api.toggleMicMute())}
            onScreenshot={async () => {
              await api.takeScreenshot();
              setSnapshot(await api.getSnapshot());
            }}
            onAddBookmark={async () => {
              await api.addBookmark();
              setSnapshot(await api.getSnapshot());
            }}
            onApplyPreset={handleApplyPreset}
            onUpdateConfig={handleSaveConfig}
            onOpenOutputDir={() => api.revealPath(config.storage.output_dir)}
          />
        ) : nav.kind === "library" ? (
          <LibraryPage
            gameFilter={nav.gameFilter}
            clips={clips}
            onOpenClip={(clip) => setPreviewClip(clip)}
            onDeleteClip={handleDeleteClip}
            onToggleFavorite={async (clip) => {
              await api.updateClipInfo(clip.id, clip.title, clip.tags, !clip.favorite);
              setClips(await api.listClips());
            }}
            onBatchDelete={async (ids) => {
              const res = await api.batchDeleteClips(ids);
              setClips(await api.listClips());
              return res;
            }}
            onRevealClip={(clip) => api.revealPath(clip.video_path)}
          />
        ) : (
          <SettingsPage
            config={config}
            initialTab={nav.tab}
            encoderCaps={snapshot.encoder_caps}
            monitors={snapshot.monitors}
            onSave={handleSaveConfig}
          />
        )}
        </div>
      </main>
    </div>
    </I18nProvider>
  );
}

export default App;
