import { Bookmark, Film, FolderOpen, Mic, Trash2 } from "lucide-react";
import { api, formatBytes, formatDuration } from "../api/client";
import { useI18n } from "../i18n";
import type { ClipMetadata } from "../types/ipc";

interface LibraryPageProps {
  gameFilter: string | null;
  clips: ClipMetadata[];
  onOpenClip: (clip: ClipMetadata) => void;
  onDeleteClip: (clip: ClipMetadata) => void;
  onRevealClip: (clip: ClipMetadata) => void;
}

export function LibraryPage({
  gameFilter,
  clips,
  onOpenClip,
  onDeleteClip,
  onRevealClip,
}: LibraryPageProps) {
  const { t } = useI18n();
  const filtered = gameFilter
    ? clips.filter((c) => c.game_name === gameFilter)
    : clips;

  return (
    <div className="p-6 space-y-4">
      <div className="flex items-center justify-between border-b border-desk-border pb-3">
        <div>
          <h1 className="text-lg font-semibold text-desk-text">
            {gameFilter ? gameFilter : t("nav.allClips")}
          </h1>
          <p className="text-xs text-desk-dim mt-0.5 font-mono">
            {t("lib.count", { n: filtered.length })}
          </p>
        </div>
      </div>

      {filtered.length === 0 ? (
        <div className="border border-dashed border-desk-border bg-desk-panel p-12 text-center space-y-2">
          <Film className="w-8 h-8 mx-auto text-desk-dim" />
          <p className="text-sm text-desk-muted">
            {gameFilter
              ? t("lib.emptyGame", { game: gameFilter })
              : t("lib.empty")}
          </p>
          <p className="text-xs text-desk-dim">{t("lib.emptyHint")}</p>
        </div>
      ) : (
        <div className="grid grid-cols-1 md:grid-cols-2 xl:grid-cols-3 gap-3">
          {filtered.map((clip) => (
            <div
              key={clip.id}
              className="bg-desk-panel border border-desk-border hover:border-desk-borderStrong flex flex-col"
            >
              <button
                onClick={() => onOpenClip(clip)}
                className="relative aspect-video bg-desk-bg border-b border-desk-border flex items-center justify-center overflow-hidden text-left"
              >
                {clip.thumb_path ? (
                  <img
                    src={api.toAssetUrl(clip.thumb_path)}
                    alt={clip.game_name}
                    className="w-full h-full object-cover"
                  />
                ) : (
                  <Film className="w-7 h-7 text-desk-dim" />
                )}
                <span className="absolute bottom-1.5 right-1.5 px-1.5 py-0.5 text-[11px] font-mono bg-black/80 text-desk-text border border-desk-border">
                  {formatDuration(clip.duration_ms)}
                </span>
                <span className="absolute top-1.5 left-1.5 px-1.5 py-0.5 text-[10px] font-mono bg-black/80 text-desk-muted border border-desk-border">
                  {clip.width}×{clip.height} · {clip.fps}fps
                </span>
              </button>

              <div className="p-3 space-y-2 flex-1 flex flex-col justify-between">
                <div>
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-sm font-medium text-desk-text truncate">
                      {clip.game_name}
                    </span>
                    <span className="text-[11px] font-mono text-desk-dim uppercase">
                      {clip.container}
                    </span>
                  </div>
                  <div className="text-[11px] text-desk-dim mt-1 font-mono">
                    {clip.profile_name} · {formatBytes(clip.size_bytes)}
                  </div>
                  <div className="flex items-center gap-2 mt-2 flex-wrap">
                    {!clip.has_embedded_audio && (
                      <span className="text-[10px] px-1.5 py-0.5 border border-desk-border text-desk-muted">
                        {t("lib.noEmbeddedAudio")}
                      </span>
                    )}
                    {clip.separate_audio_tracks.length > 0 && (
                      <span className="text-[10px] px-1.5 py-0.5 border border-desk-accent text-desk-accent">
                        {t("lib.sepTracks", { n: clip.separate_audio_tracks.length })}
                      </span>
                    )}
                    {clip.has_mic_track && (
                      <span className="inline-flex items-center gap-1 text-[10px] px-1.5 py-0.5 border border-desk-border text-desk-muted">
                        <Mic className="w-2.5 h-2.5" />
                        {t("lib.hasMic")}
                      </span>
                    )}
                    {clip.bookmark_count > 0 && (
                      <span className="inline-flex items-center gap-1 text-[10px] px-1.5 py-0.5 border border-desk-border text-desk-muted">
                        <Bookmark className="w-2.5 h-2.5" />
                        {clip.bookmark_count}
                      </span>
                    )}
                  </div>
                </div>

                <div className="flex items-center justify-end gap-1.5 pt-2 border-t border-desk-border">
                  <button
                    onClick={() => onRevealClip(clip)}
                    className="p-1.5 text-desk-muted hover:text-desk-text hover:bg-desk-raised border border-transparent hover:border-desk-border"
                    title="在资源管理器中显示"
                  >
                    <FolderOpen className="w-3.5 h-3.5" />
                  </button>
                  <button
                    onClick={() => onDeleteClip(clip)}
                    className="p-1.5 text-desk-muted hover:text-desk-rec hover:bg-desk-raised border border-transparent hover:border-desk-border"
                    title="删除录像包"
                  >
                    <Trash2 className="w-3.5 h-3.5" />
                  </button>
                </div>
              </div>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
