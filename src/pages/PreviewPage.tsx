import {
  ArrowLeft,
  Bookmark as BookmarkIcon,
  FolderOpen,
  Mic,
  MicOff,
  Scissors,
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
}

export function PreviewPage({
  clip,
  onBack,
  onReveal,
  onTrimmed,
}: PreviewPageProps) {
  const { t, locale } = useI18n();
  const isEn = locale === "en-US";
  const videoRef = useRef<HTMLVideoElement>(null);
  const micAudioRef = useRef<HTMLAudioElement>(null);
  const gameAudioRef = useRef<HTMLAudioElement>(null);

  const [bookmarks, setBookmarks] = useState<Bookmark[]>([]);
  const [micEnabled, setMicEnabled] = useState(true);
  const [trimStartSec, setTrimStartSec] = useState(0);
  const [trimEndSec, setTrimEndSec] = useState(
    Math.max(1, Math.round(clip.duration_ms / 1000))
  );
  const [trimming, setTrimming] = useState(false);
  const [trimNotice, setTrimNotice] = useState<string | null>(null);

  const separateMic = clip.separate_audio_tracks.find((t) => t.source === "mic");
  const separateGame = clip.separate_audio_tracks.find(
    (t) => t.source === "game" || t.source === "system"
  );

  useEffect(() => {
    api.getClipBookmarks(clip.id).then(setBookmarks).catch(() => setBookmarks([]));
  }, [clip.id]);

  // Synchronize external separated audio tracks with the main video element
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
    const onSeeked = () => syncTime();
    const onRate = () => tracks.forEach((a) => (a.playbackRate = video.playbackRate));

    video.addEventListener("play", onPlay);
    video.addEventListener("pause", onPause);
    video.addEventListener("seeked", onSeeked);
    video.addEventListener("ratechange", onRate);
    return () => {
      video.removeEventListener("play", onPlay);
      video.removeEventListener("pause", onPause);
      video.removeEventListener("seeked", onSeeked);
      video.removeEventListener("ratechange", onRate);
    };
  }, [clip.id, separateMic?.path, separateGame?.path]);

  useEffect(() => {
    if (micAudioRef.current) {
      micAudioRef.current.muted = !micEnabled;
    }
  }, [micEnabled]);

  const jumpTo = (ms: number) => {
    if (videoRef.current) {
      videoRef.current.currentTime = ms / 1000;
      videoRef.current.play().catch(() => {});
    }
  };

  const handleTrim = async () => {
    setTrimming(true);
    setTrimNotice(null);
    try {
      const created = await api.trimClip(
        clip.id,
        Math.round(trimStartSec * 1000),
        Math.round(trimEndSec * 1000)
      );
      setTrimNotice(
        isEn ? "Trimmed clip exported!" : "已无损裁剪导出新片段！"
      );
      onTrimmed(created);
    } catch (err) {
      setTrimNotice(String(err));
    } finally {
      setTrimming(false);
    }
  };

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
              {clip.game_name}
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
          {/* Conditional microphone toggle: ONLY shown when this clip actually recorded a mic track */}
          {clip.has_mic_track && (
            <button
              onClick={() => setMicEnabled((v) => !v)}
              className={`flex items-center gap-1.5 px-3 py-1.5 text-xs border ${
                micEnabled
                  ? "bg-desk-raised border-desk-ok text-desk-text"
                  : "bg-desk-panel border-desk-warn text-desk-warn"
              }`}
              title={
                separateMic
                  ? "独立麦克风音轨：切换预览静音"
                  : "该录像麦克风为内嵌音轨"
              }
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
          className="w-full h-full object-contain"
        />
        {separateMic && (
          <audio
            ref={micAudioRef}
            src={api.toAssetUrl(separateMic.path)}
            preload="auto"
          />
        )}
        {separateGame && (
          <audio
            ref={gameAudioRef}
            src={api.toAssetUrl(separateGame.path)}
            preload="auto"
          />
        )}
      </div>

      {/* Lossless trim bar */}
      <div className="bg-desk-panel border border-desk-border px-4 py-3 flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-2 text-xs text-desk-text font-medium">
          <Scissors className="w-3.5 h-3.5 text-desk-accent" />
          <span>{isEn ? "Lossless Trim Export" : "无损裁剪导出"}</span>
        </div>
        <div className="flex items-center gap-2 flex-wrap">
          <label className="flex items-center gap-1.5 text-xs text-desk-muted">
            <span>{isEn ? "Start" : "起点"}</span>
            <input
              type="number"
              min={0}
              step={0.5}
              value={trimStartSec}
              onChange={(e) => setTrimStartSec(Number(e.target.value))}
              className="w-20 bg-desk-bg border border-desk-border px-2 py-1 text-xs font-mono text-desk-text text-right outline-none"
            />
            <button
              onClick={() =>
                setTrimStartSec(
                  Number((videoRef.current?.currentTime ?? 0).toFixed(1))
                )
              }
              className="px-2 py-1 text-[11px] bg-desk-bg hover:bg-desk-raised border border-desk-border text-desk-muted"
            >
              {isEn ? "Now" : "当前"}
            </button>
          </label>
          <label className="flex items-center gap-1.5 text-xs text-desk-muted">
            <span>{isEn ? "End" : "终点"}</span>
            <input
              type="number"
              min={0}
              step={0.5}
              value={trimEndSec}
              onChange={(e) => setTrimEndSec(Number(e.target.value))}
              className="w-20 bg-desk-bg border border-desk-border px-2 py-1 text-xs font-mono text-desk-text text-right outline-none"
            />
            <button
              onClick={() =>
                setTrimEndSec(
                  Number((videoRef.current?.currentTime ?? 0).toFixed(1))
                )
              }
              className="px-2 py-1 text-[11px] bg-desk-bg hover:bg-desk-raised border border-desk-border text-desk-muted"
            >
              {isEn ? "Now" : "当前"}
            </button>
          </label>
          <button
            onClick={handleTrim}
            disabled={trimming}
            className="flex items-center gap-1.5 px-3 py-1 text-xs bg-desk-accent hover:bg-desk-accentHover disabled:opacity-50 text-white font-medium border border-desk-accent"
          >
            <Scissors className="w-3 h-3" />
            <span>
              {trimming
                ? isEn
                  ? "Trimming..."
                  : "裁剪中..."
                : isEn
                  ? "Export Trim"
                  : "导出片段"}
            </span>
          </button>
        </div>
      </div>
      {trimNotice && (
        <div className="px-3.5 py-2 text-xs border border-desk-accent bg-desk-panel text-desk-text">
          {trimNotice}
        </div>
      )}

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
          <div className="flex items-center gap-1.5 text-[11px] uppercase tracking-wider text-desk-dim">
            <BookmarkIcon className="w-3 h-3" />
            <span>{t("preview.bookmarks", { n: bookmarks.length })}</span>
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
