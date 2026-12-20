import { Bookmark, Clock, Film, FolderOpen, Mic, Search, Trash2 } from "lucide-react";
import { useState } from "react";
import { api, formatBytes, formatDuration, formatRecordedAt } from "../api/client";
import { useI18n } from "../i18n";
import type { ClipMetadata } from "../types/ipc";

interface LibraryPageProps {
  gameFilter: string | null;
  clips: ClipMetadata[];
  onOpenClip: (clip: ClipMetadata) => void;
  onDeleteClip: (clip: ClipMetadata) => void;
  onRevealClip: (clip: ClipMetadata) => void;
}

type SortKey = "newest" | "oldest" | "longest" | "largest";

export function LibraryPage({
  gameFilter,
  clips,
  onOpenClip,
  onDeleteClip,
  onRevealClip,
}: LibraryPageProps) {
  const { t, locale } = useI18n();
  const isEn = locale === "en-US";
  const [query, setQuery] = useState("");
  const [sortBy, setSortBy] = useState<SortKey>("newest");

  const q = query.trim().toLowerCase();
  const filtered = clips
    .filter((c) => (!gameFilter ? true : c.game_name === gameFilter))
    .filter((c) => {
      if (!q) return true;
      return (
        c.game_name.toLowerCase().includes(q) ||
        (c.exe_name ?? "").toLowerCase().includes(q) ||
        c.profile_name.toLowerCase().includes(q) ||
        formatRecordedAt(c.created_at_iso).toLowerCase().includes(q)
      );
    })
    .sort((a, b) => {
      if (sortBy === "oldest") return a.created_at_iso.localeCompare(b.created_at_iso);
      if (sortBy === "longest") return b.duration_ms - a.duration_ms;
      if (sortBy === "largest") return b.size_bytes - a.size_bytes;
      return b.created_at_iso.localeCompare(a.created_at_iso);
    });

  return (
    <div className="p-6 space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3 border-b border-desk-border pb-3">
        <div>
          <h1 className="text-lg font-semibold text-desk-text">
            {gameFilter ? gameFilter : t("nav.allClips")}
          </h1>
          <p className="text-xs text-desk-dim mt-0.5 font-mono">
            {t("lib.count", { n: filtered.length })}
          </p>
        </div>

        <div className="flex items-center gap-2">
          <div className="flex items-center gap-1.5 bg-desk-panel border border-desk-border px-2.5 py-1.5">
            <Search className="w-3.5 h-3.5 text-desk-dim" />
            <input
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder={
                isEn
                  ? "Search game, exe, time..."
                  : "搜索游戏名、进程、录制时间..."
              }
              className="bg-transparent text-xs text-desk-text outline-none w-48"
            />
          </div>
          <select
            value={sortBy}
            onChange={(e) => setSortBy(e.target.value as SortKey)}
            className="bg-desk-panel border border-desk-border px-2.5 py-1.5 text-xs text-desk-text outline-none"
          >
            <option value="newest">{isEn ? "Newest" : "最新录制"}</option>
            <option value="oldest">{isEn ? "Oldest" : "最早录制"}</option>
            <option value="longest">{isEn ? "Longest" : "时长最长"}</option>
            <option value="largest">{isEn ? "Largest" : "文件最大"}</option>
          </select>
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
                <span className="absolute bottom-1.5 right-1.5 px-1.5 py-0.5 text-[11px] font-mono bg-black/85 text-desk-text border border-desk-border">
                  {formatDuration(clip.duration_ms)}
                </span>
                <span className="absolute top-1.5 left-1.5 px-1.5 py-0.5 text-[10px] font-mono bg-black/85 text-desk-muted border border-desk-border">
                  {clip.width}×{clip.height} · {clip.fps}fps
                </span>
              </button>

              <div className="p-3 space-y-2 flex-1 flex flex-col justify-between">
                <div className="space-y-1.5">
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-sm font-medium text-desk-text truncate">
                      {clip.game_name}
                    </span>
                    <span className="text-[10px] font-mono px-1.5 py-0.5 bg-desk-bg border border-desk-border text-desk-muted uppercase shrink-0">
                      {clip.codec} · {clip.container}
                    </span>
                  </div>

                  {/* Clear recorded timestamp + exe name */}
                  <div className="flex items-center gap-1.5 text-[11px] font-mono text-desk-muted">
                    <Clock className="w-3 h-3 shrink-0 text-desk-dim" />
                    <span>{formatRecordedAt(clip.created_at_iso)}</span>
                  </div>

                  {clip.exe_name && (
                    <div className="text-[11px] font-mono text-desk-dim truncate">
                      {clip.exe_name}
                    </div>
                  )}

                  <div className="text-[11px] font-mono text-desk-dim flex items-center justify-between gap-2">
                    <span className="truncate">{clip.profile_name}</span>
                    <span className="shrink-0">{formatBytes(clip.size_bytes)}</span>
                  </div>

                  <div className="flex items-center gap-1.5 pt-1 flex-wrap">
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
                    title={isEn ? "Reveal in Explorer" : "在资源管理器中显示"}
                  >
                    <FolderOpen className="w-3.5 h-3.5" />
                  </button>
                  <button
                    onClick={() => onDeleteClip(clip)}
                    className="p-1.5 text-desk-muted hover:text-desk-rec hover:bg-desk-raised border border-transparent hover:border-desk-border"
                    title={isEn ? "Delete clip bundle" : "删除录像包"}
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
