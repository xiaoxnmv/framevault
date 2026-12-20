import {
  Bookmark,
  CheckSquare,
  Clock,
  Film,
  FolderOpen,
  Mic,
  Search,
  Star,
  Trash2,
} from "lucide-react";
import { useState } from "react";
import { api, formatBytes, formatDuration, formatRecordedAt } from "../api/client";
import { useI18n } from "../i18n";
import type { BatchDeleteResult, ClipMetadata } from "../types/ipc";

interface LibraryPageProps {
  gameFilter: string | null;
  clips: ClipMetadata[];
  onOpenClip: (clip: ClipMetadata) => void;
  onDeleteClip: (clip: ClipMetadata) => void;
  onToggleFavorite: (clip: ClipMetadata) => void;
  onBatchDelete: (clipIds: string[]) => Promise<BatchDeleteResult>;
  onRevealClip: (clip: ClipMetadata) => void;
}

type SortKey = "newest" | "oldest" | "longest" | "largest";

export function LibraryPage({
  gameFilter,
  clips,
  onOpenClip,
  onDeleteClip,
  onToggleFavorite,
  onBatchDelete,
  onRevealClip,
}: LibraryPageProps) {
  const { t, locale } = useI18n();
  const isEn = locale === "en-US";
  const [query, setQuery] = useState("");
  const [sortBy, setSortBy] = useState<SortKey>("newest");
  const [starredOnly, setStarredOnly] = useState(false);
  const [selectMode, setSelectMode] = useState(false);
  const [selectedIds, setSelectedIds] = useState<string[]>([]);
  const [notice, setNotice] = useState<string | null>(null);
  const [pendingDeleteClip, setPendingDeleteClip] = useState<ClipMetadata | null>(null);
  const [pendingBatchConfirm, setPendingBatchConfirm] = useState(false);

  const q = query.trim().toLowerCase();
  const filtered = clips
    .filter((c) => (!gameFilter ? true : c.game_name === gameFilter))
    .filter((c) => (!starredOnly ? true : c.favorite))
    .filter((c) => {
      if (!q) return true;
      return (
        c.game_name.toLowerCase().includes(q) ||
        (c.title ?? "").toLowerCase().includes(q) ||
        c.tags.some((tag) => tag.toLowerCase().includes(q)) ||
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

  const toggleSelected = (id: string) => {
    setSelectedIds((prev) =>
      prev.includes(id) ? prev.filter((x) => x !== id) : [...prev, id]
    );
  };

  const handleBatchDelete = async () => {
    if (selectedIds.length === 0) return;
    const res = await onBatchDelete(selectedIds);
    setSelectedIds([]);
    setSelectMode(false);
    setNotice(
      isEn
        ? `Deleted ${res.deleted_count} clip(s)${res.skipped_locked_count > 0 ? `, skipped ${res.skipped_locked_count} starred` : ""}.`
        : `已删除 ${res.deleted_count} 个片段${res.skipped_locked_count > 0 ? `，已跳过 ${res.skipped_locked_count} 个星标锁定片段` : ""}。`
    );
    window.setTimeout(() => setNotice(null), 3500);
  };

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

        <div className="flex items-center gap-2 flex-wrap">
          <div className="flex items-center gap-1.5 bg-desk-panel border border-desk-border px-2.5 py-1.5">
            <Search className="w-3.5 h-3.5 text-desk-dim" />
            <input
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder={
                isEn
                  ? "Search game, title, tag, time..."
                  : "搜索游戏、标题、标签、时间..."
              }
              className="bg-transparent text-xs text-desk-text outline-none w-48"
            />
          </div>

          <button
            onClick={() => setStarredOnly((v) => !v)}
            className={`flex items-center gap-1 px-2.5 py-1.5 text-xs border ${
              starredOnly
                ? "bg-desk-raised border-desk-accent text-desk-accent"
                : "bg-desk-panel border-desk-border text-desk-muted hover:text-desk-text"
            }`}
          >
            <Star className={`w-3.5 h-3.5 ${starredOnly ? "fill-current" : ""}`} />
            <span>{isEn ? "Starred" : "仅看星标"}</span>
          </button>

          <button
            onClick={() => {
              setSelectMode((v) => !v);
              setSelectedIds([]);
            }}
            className={`flex items-center gap-1 px-2.5 py-1.5 text-xs border ${
              selectMode
                ? "bg-desk-raised border-desk-accent text-desk-accent"
                : "bg-desk-panel border-desk-border text-desk-muted hover:text-desk-text"
            }`}
          >
            <CheckSquare className="w-3.5 h-3.5" />
            <span>{isEn ? "Select" : "多选"}</span>
          </button>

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

      {selectMode && (
        <div className="bg-desk-panel border border-desk-borderStrong px-4 py-2.5 flex items-center justify-between gap-3 text-xs">
          <div className="flex items-center gap-3">
            <span className="font-mono text-desk-text">
              {isEn
                ? `Selected ${selectedIds.length}`
                : `已选 ${selectedIds.length} 项`}
            </span>
            <button
              onClick={() => setSelectedIds(filtered.map((c) => c.id))}
              className="text-desk-accent hover:underline"
            >
              {isEn ? "Select all" : "全选"}
            </button>
          </div>
          <button
            onClick={() => setPendingBatchConfirm(true)}
            disabled={selectedIds.length === 0}
            className="flex items-center gap-1.5 px-3 py-1 bg-desk-rec text-white border border-desk-rec disabled:opacity-40"
          >
            <Trash2 className="w-3.5 h-3.5" />
            <span>
              {isEn ? "Move to Recycle Bin" : "移入回收站（跳过星标）"}
            </span>
          </button>
        </div>
      )}

      {notice && (
        <div className="px-3.5 py-2 text-xs border border-desk-accent bg-desk-panel text-desk-text">
          {notice}
        </div>
      )}

      {filtered.length === 0 ? (
        <div className="border border-dashed border-desk-border bg-desk-panel p-12 text-center space-y-2">
          <Film className="w-8 h-8 mx-auto text-desk-dim" />
          <p className="text-sm text-desk-muted">
            {gameFilter ? t("lib.emptyGame", { game: gameFilter }) : t("lib.empty")}
          </p>
          <p className="text-xs text-desk-dim">{t("lib.emptyHint")}</p>
        </div>
      ) : (
        <div className="grid grid-cols-1 md:grid-cols-2 xl:grid-cols-3 gap-3">
          {filtered.map((clip) => {
            const isSelected = selectedIds.includes(clip.id);
            return (
              <div
                key={clip.id}
                className={`bg-desk-panel border flex flex-col ${
                  isSelected
                    ? "border-desk-accent"
                    : "border-desk-border hover:border-desk-borderStrong"
                }`}
              >
                <button
                  onClick={() =>
                    selectMode ? toggleSelected(clip.id) : onOpenClip(clip)
                  }
                  className="relative aspect-video bg-desk-bg border-b border-desk-border flex items-center justify-center overflow-hidden text-left"
                >
                  {clip.thumb_path ? (
                    <img
                      src={api.toAssetUrl(clip.thumb_path)}
                      alt={clip.title ?? clip.game_name}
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
                  {selectMode && (
                    <input
                      type="checkbox"
                      checked={isSelected}
                      readOnly
                      className="absolute top-2 right-2 w-4 h-4 accent-desk-accent"
                    />
                  )}
                </button>

                <div className="p-3 space-y-2 flex-1 flex flex-col justify-between">
                  <div className="space-y-1.5">
                    <div className="flex items-center justify-between gap-2">
                      <span className="text-sm font-medium text-desk-text truncate">
                        {clip.title ?? clip.game_name}
                      </span>
                      <span className="text-[10px] font-mono px-1.5 py-0.5 bg-desk-bg border border-desk-border text-desk-muted uppercase shrink-0">
                        {clip.codec} · {clip.container}
                      </span>
                    </div>

                    <div className="flex items-center gap-1.5 text-[11px] font-mono text-desk-muted">
                      <Clock className="w-3 h-3 shrink-0 text-desk-dim" />
                      <span>{formatRecordedAt(clip.created_at_iso)}</span>
                    </div>

                    {clip.tags.length > 0 && (
                      <div className="flex gap-1 flex-wrap">
                        {clip.tags.map((tag) => (
                          <span
                            key={tag}
                            className="text-[10px] px-1.5 py-0.5 bg-desk-raised border border-desk-border text-desk-accent"
                          >
                            #{tag}
                          </span>
                        ))}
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

                  <div className="flex items-center justify-between pt-2 border-t border-desk-border">
                    <button
                      onClick={() => onToggleFavorite(clip)}
                      className={`p-1.5 border ${
                        clip.favorite
                          ? "text-desk-accent border-desk-accent bg-desk-raised"
                          : "text-desk-muted hover:text-desk-accent border-transparent hover:border-desk-border"
                      }`}
                      title={
                        clip.favorite
                          ? isEn
                            ? "Star-locked (protected from deletion)"
                            : "已星标锁定（防误删）"
                          : isEn
                            ? "Star & lock clip"
                            : "星标锁定防误删"
                      }
                    >
                      <Star
                        className={`w-3.5 h-3.5 ${clip.favorite ? "fill-current" : ""}`}
                      />
                    </button>
                    <div className="flex items-center gap-1">
                      <button
                        onClick={() => onRevealClip(clip)}
                        className="p-1.5 text-desk-muted hover:text-desk-text hover:bg-desk-raised border border-transparent hover:border-desk-border"
                        title={isEn ? "Reveal in Explorer" : "在资源管理器中显示"}
                      >
                        <FolderOpen className="w-3.5 h-3.5" />
                      </button>
                      <button
                        onClick={() => setPendingDeleteClip(clip)}
                        disabled={clip.favorite}
                        className="p-1.5 text-desk-muted hover:text-desk-rec hover:bg-desk-raised border border-transparent hover:border-desk-border disabled:opacity-30"
                        title={
                          clip.favorite
                            ? isEn
                              ? "Unstar first to delete"
                              : "请先取消星标再删除"
                            : isEn
                              ? "Move to Recycle Bin"
                              : "移入回收站"
                        }
                      >
                        <Trash2 className="w-3.5 h-3.5" />
                      </button>
                    </div>
                  </div>
                </div>
              </div>
            );
          })}
        </div>
      )}

      {/* Double-confirmation modal for moving single or batch clips to Windows Recycle Bin */}
      {(pendingDeleteClip || pendingBatchConfirm) && (
        <div className="fixed inset-0 z-50 bg-black/70 flex items-center justify-center p-4">
          <div className="bg-desk-panel border border-desk-borderStrong max-w-sm w-full p-5 space-y-4">
            <div className="space-y-1.5">
              <h3 className="text-sm font-semibold text-desk-text">
                {pendingBatchConfirm
                  ? isEn
                    ? `Move ${selectedIds.length} clip(s) to Recycle Bin?`
                    : `确认将 ${selectedIds.length} 个录像移入回收站？`
                  : isEn
                    ? "Move clip to Recycle Bin?"
                    : "确认将此录像移入回收站？"}
              </h3>
              <p className="text-xs text-desk-muted leading-relaxed">
                {pendingBatchConfirm
                  ? isEn
                    ? "Starred clips will be skipped automatically. Deleted files can be restored from the Windows Recycle Bin."
                    : "已星标锁定的片段会自动跳过。删除后可在 Windows 回收站中还原。"
                  : isEn
                    ? `"${pendingDeleteClip?.title ?? pendingDeleteClip?.game_name}" and its separated audio files will be moved to the Windows Recycle Bin.`
                    : `「${pendingDeleteClip?.title ?? pendingDeleteClip?.game_name}」及其伴生音轨将移入 Windows 回收站，可随时还原。`}
              </p>
            </div>
            <div className="flex justify-end gap-2">
              <button
                onClick={() => {
                  setPendingDeleteClip(null);
                  setPendingBatchConfirm(false);
                }}
                className="px-3 py-1.5 text-xs bg-desk-bg hover:bg-desk-raised border border-desk-border text-desk-muted hover:text-desk-text"
              >
                {isEn ? "Cancel" : "取消"}
              </button>
              <button
                onClick={async () => {
                  if (pendingBatchConfirm) {
                    setPendingBatchConfirm(false);
                    await handleBatchDelete();
                  } else if (pendingDeleteClip) {
                    const target = pendingDeleteClip;
                    setPendingDeleteClip(null);
                    onDeleteClip(target);
                  }
                }}
                className="px-3 py-1.5 text-xs font-medium bg-desk-rec border border-desk-rec text-white hover:opacity-90"
              >
                {isEn ? "Move to Recycle Bin" : "确认移入回收站"}
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
