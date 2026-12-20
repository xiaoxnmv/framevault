import {
  ArrowLeft,
  Bookmark as BookmarkIcon,
  Download,
  FolderOpen,
  Mic,
  MicOff,
  Save,
  Scissors,
  Star,
  Volume2,
} from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { api, formatBytes, formatDuration, formatRecordedAt } from "../api/client";
import { useI18n } from "../i18n";
import type { Bookmark, ClipMetadata } from "../types/ipc";

interface PreviewPageProps {
  clip: ClipMetadata;
  onBack: () => void;
  onReveal: (path: string) => void;
  onTrimmed: (newClip: ClipMetadata) => void;
  onUpdated: (updated: ClipMetadata) => void;
}

export function PreviewPage({
  clip,
  onBack,
  onReveal,
  onTrimmed,
  onUpdated,
}: PreviewPageProps) {
  const { t, locale } = useI18n();
  const isEn = locale === "en-US";
  const videoRef = useRef<HTMLVideoElement>(null);
  const micAudioRef = useRef<HTMLAudioElement>(null);
  const gameAudioRef = useRef<HTMLAudioElement>(null);

  const totalSecs = Math.max(1, Number((clip.duration_ms / 1000).toFixed(1)));
  const [bookmarks, setBookmarks] = useState<Bookmark[]>([]);
  const [micEnabled, setMicEnabled] = useState(true);
  const [gameVol, setGameVol] = useState(1);
  const [micVol, setMicVol] = useState(1);
  const [playheadSec, setPlayheadSec] = useState(0);
  const [trimStartSec, setTrimStartSec] = useState(0);
  const [trimEndSec, setTrimEndSec] = useState(totalSecs);
  const [trimming, setTrimming] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);

  const [titleDraft, setTitleDraft] = useState(clip.title ?? "");
  const [tagsDraft, setTagsDraft] = useState(clip.tags.join(", "));

  const separateMic = clip.separate_audio_tracks.find((t) => t.source === "mic");
  const separateGame = clip.separate_audio_tracks.find(
    (t) => t.source === "game" || t.source === "system"
  );

  useEffect(() => {
    setNotice(null);
    setPlayheadSec(0);
    setTitleDraft(clip.title ?? "");
    setTagsDraft(clip.tags.join(", "));
    setTrimStartSec(0);
    setTrimEndSec(Math.max(1, Number((clip.duration_ms / 1000).toFixed(1))));
    api.getClipBookmarks(clip.id).then(setBookmarks).catch(() => setBookmarks([]));
  }, [clip.id]);

  // Synchronize external separated audio tracks + playhead with main video element
  useEffect(() => {
    const video = videoRef.current;
    if (!video) return;

    const tracks = [micAudioRef.current, gameAudioRef.current].filter(
      Boolean
    ) as HTMLAudioElement[];

    const syncTime = () => {
      for (const a of tracks) {
        if (Math.abs(a.currentTime - video.currentTime) > 0.08) {
          a.currentTime = video.currentTime;
        }
      }
    };
    const onPlay = () => {
      syncTime();
      tracks.forEach((a) => a.play().catch(() => {}));
    };
    const onPause = () => tracks.forEach((a) => a.pause());
    const onSeeked = () => {
      setPlayheadSec(video.currentTime);
      syncTime();
    };
    const onTimeUpdate = () => setPlayheadSec(video.currentTime);
    const onRate = () => tracks.forEach((a) => (a.playbackRate = video.playbackRate));

    video.addEventListener("playing", onPlay);
    video.addEventListener("pause", onPause);
    video.addEventListener("waiting", onPause);
    video.addEventListener("seeked", onSeeked);
    video.addEventListener("timeupdate", onTimeUpdate);
    video.addEventListener("ratechange", onRate);
    return () => {
      video.removeEventListener("playing", onPlay);
      video.removeEventListener("pause", onPause);
      video.removeEventListener("waiting", onPause);
      video.removeEventListener("seeked", onSeeked);
      video.removeEventListener("timeupdate", onTimeUpdate);
      video.removeEventListener("ratechange", onRate);
    };
  }, [clip.id, separateMic?.path, separateGame?.path]);

  // DaVinci-style keyboard shortcuts: Space (play/pause), I (in-point), O (out-point), Left/Right (±1s)
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const tag = (e.target as HTMLElement | null)?.tagName;
      if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") return;
      const video = videoRef.current;
      if (!video) return;

      if (e.code === "Space") {
        e.preventDefault();
        if (video.paused) video.play().catch(() => {});
        else video.pause();
      } else if (e.key === "i" || e.key === "I") {
        setTrimStartSec(Number(Math.min(video.currentTime, trimEndSec - 0.5).toFixed(1)));
      } else if (e.key === "o" || e.key === "O") {
        setTrimEndSec(Number(Math.max(video.currentTime, trimStartSec + 0.5).toFixed(1)));
      } else if (e.key === "ArrowLeft") {
        video.currentTime = Math.max(0, video.currentTime - 1);
      } else if (e.key === "ArrowRight") {
        video.currentTime = Math.min(totalSecs, video.currentTime + 1);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [trimStartSec, trimEndSec, totalSecs]);

  useEffect(() => {
    if (micAudioRef.current) {
      micAudioRef.current.muted = !micEnabled;
      micAudioRef.current.volume = micVol;
    }
  }, [micEnabled, micVol]);

  useEffect(() => {
    if (gameAudioRef.current) {
      gameAudioRef.current.volume = gameVol;
    } else if (videoRef.current) {
      videoRef.current.volume = gameVol;
    }
  }, [gameVol]);

  const jumpTo = (ms: number) => {
    if (videoRef.current) {
      videoRef.current.currentTime = ms / 1000;
      videoRef.current.play().catch(() => {});
    }
  };

  const handleTrim = async () => {
    setTrimming(true);
    setNotice(null);
    try {
      const created = await api.trimClip(
        clip.id,
        Math.round(trimStartSec * 1000),
        Math.round(trimEndSec * 1000)
      );
      setNotice(isEn ? "Trimmed clip exported!" : "已无损裁剪导出新片段！");
      onTrimmed(created);
    } catch (err) {
      setNotice(String(err));
    } finally {
      setTrimming(false);
    }
  };

  const handleSaveInfo = async () => {
    const tags = tagsDraft
      .split(",")
      .map((s) => s.trim())
      .filter(Boolean);
    const updated = await api.updateClipInfo(
      clip.id,
      titleDraft.trim() || null,
      tags,
      clip.favorite
    );
    onUpdated(updated);
    setNotice(isEn ? "Details saved" : "标题与标签已保存");
  };

  const handleToggleFavorite = async () => {
    const updated = await api.updateClipInfo(
      clip.id,
      clip.title,
      clip.tags,
      !clip.favorite
    );
    onUpdated(updated);
  };

  const handleExportBookmarks = async (fmt: "chapters" | "csv") => {
    try {
      const path = await api.exportBookmarks(clip.id, fmt);
      setNotice(
        isEn ? `Exported: ${path}` : `已导出书签：${path}`
      );
    } catch (err) {
      setNotice(String(err));
    }
  };

  const pct = (sec: number) => Math.max(0, Math.min(100, (sec / totalSecs) * 100));

  return (
    <div className="p-6 space-y-4 max-w-5xl">
      <div className="flex items-center justify-between border-b border-desk-border pb-3 gap-4">
        <div className="flex items-center gap-3 min-w-0">
          <button
            onClick={onBack}
            className="flex items-center gap-1.5 px-2.5 py-1.5 text-xs bg-desk-panel hover:bg-desk-raised border border-desk-border text-desk-text shrink-0"
          >
            <ArrowLeft className="w-3.5 h-3.5" />
            <span>{t("common.back")}</span>
          </button>
          <div className="min-w-0">
            <h1 className="text-base font-semibold text-desk-text truncate">
              {clip.title ?? clip.game_name}
            </h1>
            <p className="text-[11px] font-mono text-desk-dim">
              {formatRecordedAt(clip.created_at_iso)} · {formatDuration(clip.duration_ms)} ·{" "}
              {clip.width}×{clip.height} · {clip.fps}fps ·{" "}
              {clip.codec.toUpperCase()} · {formatBytes(clip.size_bytes)}
              {clip.exe_name ? ` · ${clip.exe_name}` : ""}
            </p>
          </div>
        </div>

        <div className="flex items-center gap-2 shrink-0">
          <button
            onClick={handleToggleFavorite}
            className={`flex items-center gap-1.5 px-2.5 py-1.5 text-xs border ${
              clip.favorite
                ? "bg-desk-raised border-desk-accent text-desk-accent"
                : "bg-desk-panel border-desk-border text-desk-muted hover:text-desk-text"
            }`}
          >
            <Star className={`w-3.5 h-3.5 ${clip.favorite ? "fill-current" : ""}`} />
            <span>{clip.favorite ? (isEn ? "Locked" : "已锁定") : isEn ? "Lock" : "星标"}</span>
          </button>

          {/* Conditional microphone toggle: ONLY shown when this clip actually recorded a mic track */}
          {clip.has_mic_track && (
            <button
              onClick={() => setMicEnabled((v) => !v)}
              className={`flex items-center gap-1.5 px-3 py-1.5 text-xs border ${
                micEnabled
                  ? "bg-desk-raised border-desk-ok text-desk-text"
                  : "bg-desk-panel border-desk-warn text-desk-warn"
              }`}
            >
              {micEnabled ? (
                <Mic className="w-3.5 h-3.5 text-desk-ok" />
              ) : (
                <MicOff className="w-3.5 h-3.5 text-desk-warn" />
              )}
              <span>{micEnabled ? t("preview.micOn") : t("preview.micOff")}</span>
            </button>
          )}

          <button
            onClick={() => onReveal(clip.video_path)}
            className="flex items-center gap-1.5 px-3 py-1.5 text-xs bg-desk-panel hover:bg-desk-raised border border-desk-border text-desk-text"
          >
            <FolderOpen className="w-3.5 h-3.5" />
            <span>{t("common.revealFile")}</span>
          </button>
        </div>
      </div>

      {/* Player */}
      <div className="bg-black border border-desk-border aspect-video flex items-center justify-center">
        <video
          ref={videoRef}
          src={api.toAssetUrl(clip.video_path)}
          controls
          preload="metadata"
          onError={() => setNotice(isEn
            ? "Playback failed. Check the file location and video codec."
            : "无法播放，请检查视频文件是否存在、格式是否受支持。")}
          className="w-full h-full object-contain"
        />
        {separateMic && (
          <audio ref={micAudioRef} src={api.toAssetUrl(separateMic.path)} preload="auto" />
        )}
        {separateGame && (
          <audio ref={gameAudioRef} src={api.toAssetUrl(separateGame.path)} preload="auto" />
        )}
      </div>

      {/* DaVinci-style visual dual-handle trim timeline + independent track volume */}
      <div className="bg-desk-panel border border-desk-border p-4 space-y-3">
        <div className="flex items-center justify-between gap-3 flex-wrap">
          <div className="flex items-center gap-2 text-xs text-desk-text font-medium">
            <Scissors className="w-3.5 h-3.5 text-desk-accent" />
            <span>
              {isEn
                ? "Visual Trim Timeline (Space / I / O / ← →)"
                : "可视化裁剪时间轴（Space 播放 · I 入点 · O 出点 · ← → 微调）"}
            </span>
          </div>
          <div className="flex items-center gap-3 text-[11px] font-mono text-desk-muted">
            <label className="flex items-center gap-1.5">
              <Volume2 className="w-3.5 h-3.5" />
              <span>{isEn ? "Game" : "游戏"}</span>
              <input
                type="range"
                min={0}
                max={1}
                step={0.05}
                value={gameVol}
                onChange={(e) => setGameVol(Number(e.target.value))}
                className="w-16 accent-desk-accent"
              />
            </label>
            {separateMic && (
              <label className="flex items-center gap-1.5">
                <Mic className="w-3.5 h-3.5" />
                <span>{isEn ? "Mic" : "麦"}</span>
                <input
                  type="range"
                  min={0}
                  max={1}
                  step={0.05}
                  value={micVol}
                  onChange={(e) => setMicVol(Number(e.target.value))}
                  className="w-16 accent-desk-accent"
                />
              </label>
            )}
          </div>
        </div>

        {/* Interactive timeline bar with amber selected range & bookmark ticks */}
        <div className="relative h-8 bg-desk-bg border border-desk-border select-none">
          <div
            className="absolute top-0 bottom-0 bg-desk-accent/25 border-x-2 border-desk-accent"
            style={{
              left: `${pct(trimStartSec)}%`,
              width: `${Math.max(0.5, pct(trimEndSec) - pct(trimStartSec))}%`,
            }}
          />
          {bookmarks.map((bm) => (
            <button
              key={bm.id}
              onClick={() => jumpTo(bm.timestamp_ms)}
              title={`${formatDuration(bm.timestamp_ms)} ${bm.label}`}
              className="absolute top-0 bottom-0 w-1 bg-desk-ok hover:w-1.5"
              style={{ left: `${pct(bm.timestamp_ms / 1000)}%` }}
            />
          ))}
          <div
            className="absolute top-0 bottom-0 w-0.5 bg-desk-text pointer-events-none"
            style={{ left: `${pct(playheadSec)}%` }}
          />
        </div>

        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-3 flex-wrap text-xs">
            <label className="flex items-center gap-1.5 text-desk-muted">
              <span>{isEn ? "In" : "入点"}</span>
              <input
                type="number"
                min={0}
                max={totalSecs}
                step={0.5}
                value={trimStartSec}
                onChange={(e) => setTrimStartSec(Number(e.target.value))}
                className="w-20 bg-desk-bg border border-desk-border px-2 py-1 text-xs font-mono text-desk-text text-right outline-none"
              />
            </label>
            <label className="flex items-center gap-1.5 text-desk-muted">
              <span>{isEn ? "Out" : "出点"}</span>
              <input
                type="number"
                min={0}
                max={totalSecs}
                step={0.5}
                value={trimEndSec}
                onChange={(e) => setTrimEndSec(Number(e.target.value))}
                className="w-20 bg-desk-bg border border-desk-border px-2 py-1 text-xs font-mono text-desk-text text-right outline-none"
              />
            </label>
            <span className="font-mono text-[11px] text-desk-dim">
              {formatDuration(Math.max(0, (trimEndSec - trimStartSec) * 1000))}
            </span>
          </div>

          <button
            onClick={handleTrim}
            disabled={trimming}
            className="flex items-center gap-1.5 px-3.5 py-1.5 text-xs bg-desk-accent hover:bg-desk-accentHover disabled:opacity-50 text-black font-medium border border-desk-accent"
          >
            <Scissors className="w-3 h-3" />
            <span>
              {trimming
                ? isEn
                  ? "Trimming..."
                  : "裁剪中..."
                : isEn
                  ? "Export Trim"
                  : "无损导出片段"}
            </span>
          </button>
        </div>
      </div>

      {notice && (
        <div className="px-3.5 py-2 text-xs border border-desk-accent bg-desk-panel text-desk-text">
          {notice}
        </div>
      )}

      {/* Rename + Tags editor */}
      <div className="bg-desk-panel border border-desk-border p-4 flex flex-wrap items-center gap-2.5">
        <input
          value={titleDraft}
          onChange={(e) => setTitleDraft(e.target.value)}
          placeholder={isEn ? "Custom clip title..." : "自定义录像标题..."}
          className="flex-1 min-w-[180px] bg-desk-bg border border-desk-border px-2.5 py-1.5 text-xs text-desk-text outline-none focus:border-desk-accent"
        />
        <input
          value={tagsDraft}
          onChange={(e) => setTagsDraft(e.target.value)}
          placeholder={isEn ? "Tags (comma separated)" : "标签（逗号分隔，如 五杀, 教学）"}
          className="flex-1 min-w-[180px] bg-desk-bg border border-desk-border px-2.5 py-1.5 text-xs text-desk-text outline-none focus:border-desk-accent"
        />
        <button
          onClick={handleSaveInfo}
          className="flex items-center gap-1.5 px-3 py-1.5 text-xs bg-desk-raised hover:bg-desk-bg border border-desk-borderStrong text-desk-text"
        >
          <Save className="w-3.5 h-3.5" />
          <span>{isEn ? "Save Info" : "保存信息"}</span>
        </button>
      </div>

      {/* Track list + bookmarks */}
      <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
        <div className="bg-desk-panel border border-desk-border p-4 space-y-2">
          <div className="text-[11px] uppercase tracking-wider text-desk-dim">
            {t("preview.tracks")}
          </div>
          <div className="text-xs font-mono space-y-1.5 text-desk-muted">
            <div className="flex justify-between gap-2">
              <span className="truncate">{clip.video_path}</span>
              <span className="shrink-0 text-desk-dim">
                {clip.has_embedded_audio ? "含音轨" : "纯画面"}
              </span>
            </div>
            {clip.separate_audio_tracks.map((track) => (
              <div
                key={track.path}
                className="flex justify-between gap-2 border-t border-desk-border pt-1.5"
              >
                <span className="truncate text-desk-text">{track.path}</span>
                <span className="shrink-0 uppercase text-desk-accent">
                  {track.source} · {track.format}
                </span>
              </div>
            ))}
          </div>
        </div>

        <div className="bg-desk-panel border border-desk-border p-4 space-y-2">
          <div className="flex items-center justify-between gap-2">
            <div className="flex items-center gap-1.5 text-[11px] uppercase tracking-wider text-desk-dim">
              <BookmarkIcon className="w-3 h-3" />
              <span>{t("preview.bookmarks", { n: bookmarks.length })}</span>
            </div>
            {bookmarks.length > 0 && (
              <div className="flex gap-1.5">
                <button
                  onClick={() => handleExportBookmarks("chapters")}
                  className="flex items-center gap-1 px-2 py-0.5 text-[10px] bg-desk-bg hover:bg-desk-raised border border-desk-border text-desk-muted hover:text-desk-text"
                >
                  <Download className="w-2.5 h-2.5" />
                  <span>{isEn ? "Chapters" : "章节 TXT"}</span>
                </button>
                <button
                  onClick={() => handleExportBookmarks("csv")}
                  className="flex items-center gap-1 px-2 py-0.5 text-[10px] bg-desk-bg hover:bg-desk-raised border border-desk-border text-desk-muted hover:text-desk-text"
                >
                  <Download className="w-2.5 h-2.5" />
                  <span>CSV</span>
                </button>
              </div>
            )}
          </div>
          {bookmarks.length === 0 ? (
            <p className="text-xs text-desk-dim">{t("preview.noBookmarks")}</p>
          ) : (
            <div className="space-y-1">
              {bookmarks.map((bm) => (
                <button
                  key={bm.id}
                  onClick={() => jumpTo(bm.timestamp_ms)}
                  className="w-full flex items-center justify-between px-2.5 py-1.5 text-xs bg-desk-bg hover:bg-desk-raised border border-desk-border text-left"
                >
                  <span className="text-desk-text truncate">{bm.label}</span>
                  <span className="font-mono text-desk-accent shrink-0 ml-2">
                    {formatDuration(bm.timestamp_ms)}
                  </span>
                </button>
              ))}
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
