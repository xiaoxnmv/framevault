use crate::capture::muxer::{write_clip_meta, ClipMetadata};
use crate::capture::ring_buffer::Bookmark;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchDeleteResult {
    pub deleted_count: usize,
    pub skipped_locked_count: usize,
}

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

pub fn update_clip_details(
    output_dir: &str,
    clip_id: &str,
    title: Option<String>,
    tags: Vec<String>,
    favorite: bool,
) -> Result<ClipMetadata, String> {
    let clips = scan_clips(output_dir);
    let Some(mut target) = clips.into_iter().find(|c| c.id == clip_id) else {
        return Err("未找到指定录像".to_string());
    };
    let clean_title = title.and_then(|s| {
        let t = s.trim().to_string();
        if t.is_empty() { None } else { Some(t) }
    });
    let clean_tags: Vec<String> = tags
        .into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    target.title = clean_title;
    target.tags = clean_tags;
    target.favorite = favorite;

    let video_path = PathBuf::from(&target.video_path);
    let Some(parent) = video_path.parent() else {
        return Err("无效的录像目录".to_string());
    };
    write_clip_meta(&parent.join("clip_meta.json"), &target)?;
    Ok(target)
}

#[cfg(windows)]
fn move_to_recycle_bin(dir: &Path) -> Result<(), String> {
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::{
        SHFileOperationW, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT,
        FO_DELETE, SHFILEOPSTRUCTW,
    };

    // SHFileOperationW requires a double-null-terminated UTF-16 path string.
    let mut wide: Vec<u16> = dir
        .to_string_lossy()
        .encode_utf16()
        .chain([0u16, 0u16])
        .collect();

    let mut op = SHFILEOPSTRUCTW {
        hwnd: Default::default(),
        wFunc: FO_DELETE,
        pFrom: PCWSTR(wide.as_mut_ptr()),
        pTo: PCWSTR::null(),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT).0 as u16,
        fAnyOperationsAborted: Default::default(),
        hNameMappings: std::ptr::null_mut(),
        lpszProgressTitle: PCWSTR::null(),
    };

    let code = unsafe { SHFileOperationW(&mut op) };
    if code != 0 || op.fAnyOperationsAborted.as_bool() {
        return Err(format!("移入回收站失败 (code={code})"));
    }
    Ok(())
}

pub fn delete_clip_bundle(output_dir: &str, clip_id: &str) -> Result<(), String> {
    let clips = scan_clips(output_dir);
    let Some(target) = clips.into_iter().find(|c| c.id == clip_id) else {
        return Err("未找到指定录像".to_string());
    };
    if target.favorite {
        return Err("该录像已星标锁定，请先取消星标再删除".to_string());
    }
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
        #[cfg(windows)]
        {
            // Canonicalized \\?\C:\... prefix is rejected by SHFileOperationW; strip verbatim prefix.
            let raw = parent_canon.to_string_lossy();
            let clean = raw.strip_prefix("\\\\?\\").unwrap_or(&raw);
            move_to_recycle_bin(Path::new(clean))?;
        }
        #[cfg(not(windows))]
        {
            fs::remove_dir_all(&parent_canon).map_err(|e| format!("删除录像目录失败: {e}"))?;
        }
    }
    Ok(())
}

pub fn batch_delete_clips(
    output_dir: &str,
    clip_ids: &[String],
) -> Result<BatchDeleteResult, String> {
    let clips = scan_clips(output_dir);
    let mut deleted_count = 0usize;
    let mut skipped_locked_count = 0usize;

    for id in clip_ids {
        let Some(target) = clips.iter().find(|c| &c.id == id) else {
            continue;
        };
        if target.favorite {
            skipped_locked_count += 1;
            continue;
        }
        if delete_clip_bundle(output_dir, id).is_ok() {
            deleted_count += 1;
        }
    }

    Ok(BatchDeleteResult {
        deleted_count,
        skipped_locked_count,
    })
}

fn format_timecode(ms: u64) -> String {
    let total_secs = ms / 1000;
    let h = total_secs / 3600;
    let m = (total_secs % 3600) / 60;
    let s = total_secs % 60;
    if h > 0 {
        format!("{h:02}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

pub fn export_clip_bookmarks(
    output_dir: &str,
    clip_id: &str,
    format: &str,
) -> Result<String, String> {
    let clips = scan_clips(output_dir);
    let Some(target) = clips.into_iter().find(|c| c.id == clip_id) else {
        return Err("未找到指定录像".to_string());
    };
    let bookmarks = load_clip_bookmarks(&target);
    if bookmarks.is_empty() {
        return Err("该录像没有可导出的书签".to_string());
    }
    let video_path = PathBuf::from(&target.video_path);
    let Some(parent) = video_path.parent() else {
        return Err("无效的录像目录".to_string());
    };

    let (file_name, content) = match format {
        "csv" => {
            let mut out = String::from("Timecode,Label\n");
            for bm in &bookmarks {
                let escaped = bm.label.replace('"', "\"\"");
                out.push_str(&format!("{},\"{}\"\n", format_timecode(bm.timestamp_ms), escaped));
            }
            ("clip_markers.csv", out)
        }
        _ => {
            let mut out = String::new();
            for bm in &bookmarks {
                out.push_str(&format!("{} {}\n", format_timecode(bm.timestamp_ms), bm.label));
            }
            ("clip_chapters.txt", out)
        }
    };

    let out_path = parent.join(file_name);
    fs::write(&out_path, content).map_err(|e| format!("导出书签失败: {e}"))?;
    Ok(out_path.to_string_lossy().to_string())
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
    use crate::capture::muxer::write_clip_bookmarks;
    use crate::config::{VideoCodec, VideoContainer};

    fn make_meta(id: &str, video_path: String, favorite: bool, bookmarks_path: Option<String>) -> ClipMetadata {
        ClipMetadata {
            id: id.into(),
            game_name: "桌面".into(),
            exe_name: None,
            created_at_iso: "2026-12-21T03:00:00Z".into(),
            duration_ms: 10_000,
            container: VideoContainer::Mp4,
            codec: VideoCodec::H264,
            width: 1920,
            height: 1080,
            fps: 60,
            video_path,
            thumb_path: None,
            bookmarks_path,
            bookmark_count: 0,
            has_embedded_audio: false,
            has_mic_track: true,
            mic_embedded: false,
            separate_audio_tracks: Vec::new(),
            profile_name: "无声视频 + 独立音频".into(),
            size_bytes: 4,
            title: None,
            tags: Vec::new(),
            favorite,
        }
    }

    #[test]
    fn scans_and_deletes_clip_bundle() {
        let tmp = tempfile::tempdir().unwrap();
        let clip_dir = tmp.path().join("桌面").join("2026-12-21_03-00-00");
        fs::create_dir_all(&clip_dir).unwrap();
        let video_path = clip_dir.join("clip.mp4");
        fs::write(&video_path, b"fake").unwrap();

        let meta = make_meta("clip-1", video_path.to_string_lossy().to_string(), false, None);
        write_clip_meta(&clip_dir.join("clip_meta.json"), &meta).unwrap();

        let found = scan_clips(tmp.path().to_str().unwrap());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id, "clip-1");
        assert!(found[0].has_mic_track);

        delete_clip_bundle(tmp.path().to_str().unwrap(), "clip-1").unwrap();
        assert!(scan_clips(tmp.path().to_str().unwrap()).is_empty());
    }

    #[test]
    fn star_lock_protects_clip_and_batch_delete_skips_it() {
        let tmp = tempfile::tempdir().unwrap();
        let d1 = tmp.path().join("桌面").join("c1");
        let d2 = tmp.path().join("桌面").join("c2");
        fs::create_dir_all(&d1).unwrap();
        fs::create_dir_all(&d2).unwrap();
        let v1 = d1.join("clip.mp4");
        let v2 = d2.join("clip.mp4");
        fs::write(&v1, b"1").unwrap();
        fs::write(&v2, b"2").unwrap();

        let m1 = make_meta("c1", v1.to_string_lossy().to_string(), true, None);
        let m2 = make_meta("c2", v2.to_string_lossy().to_string(), false, None);
        write_clip_meta(&d1.join("clip_meta.json"), &m1).unwrap();
        write_clip_meta(&d2.join("clip_meta.json"), &m2).unwrap();

        assert!(delete_clip_bundle(tmp.path().to_str().unwrap(), "c1").is_err());

        let updated = update_clip_details(
            tmp.path().to_str().unwrap(),
            "c1",
            Some("精彩五杀".into()),
            vec!["FPS".into(), "高光".into()],
            true,
        )
        .unwrap();
        assert_eq!(updated.title.as_deref(), Some("精彩五杀"));
        assert_eq!(updated.tags.len(), 2);

        let res = batch_delete_clips(tmp.path().to_str().unwrap(), &["c1".into(), "c2".into()]).unwrap();
        assert_eq!(res.deleted_count, 1);
        assert_eq!(res.skipped_locked_count, 1);
        assert_eq!(scan_clips(tmp.path().to_str().unwrap()).len(), 1);
    }

    #[test]
    fn exports_bookmarks_as_chapters_and_csv() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path().join("桌面").join("bm");
        fs::create_dir_all(&d).unwrap();
        let v = d.join("clip.mp4");
        let bp = d.join("clip_bookmarks.json");
        fs::write(&v, b"1").unwrap();
        write_clip_bookmarks(
            &bp,
            &[Bookmark {
                id: "b1".into(),
                label: "Opening Kill".into(),
                timestamp_ms: 15_000,
                created_at_iso: "2026-12-21T03:00:15Z".into(),
            }],
        )
        .unwrap();
        write_clip_meta(
            &d.join("clip_meta.json"),
            &make_meta("bm1", v.to_string_lossy().to_string(), false, Some(bp.to_string_lossy().to_string())),
        )
        .unwrap();

        let txt = export_clip_bookmarks(tmp.path().to_str().unwrap(), "bm1", "chapters").unwrap();
        let csv = export_clip_bookmarks(tmp.path().to_str().unwrap(), "bm1", "csv").unwrap();
        assert!(fs::read_to_string(txt).unwrap().contains("00:15 Opening Kill"));
        assert!(fs::read_to_string(csv).unwrap().contains("Timecode,Label"));
    }
}
