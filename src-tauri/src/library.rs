use crate::capture::muxer::ClipMetadata;
use crate::capture::ring_buffer::Bookmark;
use std::fs;
use std::path::{Path, PathBuf};

pub fn scan_clips(output_dir: &str) -> Vec<ClipMetadata> {
    let root = Path::new(output_dir);
    if !root.exists() {
        return Vec::new();
    }
    let mut clips = Vec::new();
    visit_dir(root, &mut clips);
    clips.sort_by(|a, b| b.created_at_iso.cmp(&a.created_at_iso));
    clips
}

fn visit_dir(dir: &Path, out: &mut Vec<ClipMetadata>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let meta_path = path.join("clip_meta.json");
            if meta_path.is_file() {
                if let Ok(raw) = fs::read_to_string(&meta_path) {
                    if let Ok(meta) = serde_json::from_str::<ClipMetadata>(&raw) {
                        out.push(meta);
                    }
                }
            } else {
                visit_dir(&path, out);
            }
        }
    }
}

pub fn load_clip_bookmarks(meta: &ClipMetadata) -> Vec<Bookmark> {
    let Some(ref path) = meta.bookmarks_path else {
        return Vec::new();
    };
    let Ok(raw) = fs::read_to_string(path) else {
        return Vec::new();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

pub fn delete_clip_bundle(output_dir: &str, clip_id: &str) -> Result<(), String> {
    let clips = scan_clips(output_dir);
    let Some(target) = clips.into_iter().find(|c| c.id == clip_id) else {
        return Err("未找到指定录像".to_string());
    };
    let video_path = PathBuf::from(&target.video_path);
    if let Some(parent) = video_path.parent() {
        let root_canon = fs::canonicalize(output_dir)
            .map_err(|e| format!("无法解析输出目录: {e}"))?;
        let parent_canon = fs::canonicalize(parent)
            .map_err(|e| format!("无法解析录像目录: {e}"))?;
        if !parent_canon.starts_with(&root_canon) || parent_canon == root_canon {
            return Err("拒绝删除输出目录之外或根目录本身的路径".to_string());
        }
        if !parent_canon.join("clip_meta.json").is_file() {
            return Err("目标目录缺少 clip_meta.json，已取消删除".to_string());
        }
        fs::remove_dir_all(&parent_canon).map_err(|e| format!("删除录像目录失败: {e}"))?;
    }
    Ok(())
}

pub fn open_in_explorer(path: &str) -> Result<(), String> {
    let p = Path::new(path);
    if !p.exists() {
        return Err("目标路径不存在".to_string());
    }
    #[cfg(windows)]
    {
        if p.is_file() {
            std::process::Command::new("explorer")
                .args(["/select,", path])
                .spawn()
                .map_err(|e| format!("打开资源管理器失败: {e}"))?;
        } else {
            std::process::Command::new("explorer")
                .arg(path)
                .spawn()
                .map_err(|e| format!("打开目录失败: {e}"))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capture::muxer::write_clip_meta;
    use crate::config::{VideoCodec, VideoContainer};

    #[test]
    fn scans_and_deletes_clip_bundle() {
        let tmp = tempfile::tempdir().unwrap();
        let clip_dir = tmp.path().join("桌面").join("2026-12-21_03-00-00");
        fs::create_dir_all(&clip_dir).unwrap();
        let video_path = clip_dir.join("clip.mp4");
        fs::write(&video_path, b"fake").unwrap();

        let meta = ClipMetadata {
            id: "clip-1".into(),
            game_name: "桌面".into(),
            exe_name: None,
            created_at_iso: "2026-12-21T03:00:00Z".into(),
            duration_ms: 10_000,
            container: VideoContainer::Mp4,
            codec: VideoCodec::H264,
            width: 1920,
            height: 1080,
            fps: 60,
            video_path: video_path.to_string_lossy().to_string(),
            thumb_path: None,
            bookmarks_path: None,
            bookmark_count: 0,
            has_embedded_audio: false,
            has_mic_track: true,
            mic_embedded: false,
            separate_audio_tracks: Vec::new(),
            profile_name: "无声视频 + 独立音频".into(),
            size_bytes: 4,
        };
        write_clip_meta(&clip_dir.join("clip_meta.json"), &meta).unwrap();

        let found = scan_clips(tmp.path().to_str().unwrap());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id, "clip-1");
        assert!(found[0].has_mic_track);

        delete_clip_bundle(tmp.path().to_str().unwrap(), "clip-1").unwrap();
        assert!(scan_clips(tmp.path().to_str().unwrap()).is_empty());
    }
}
