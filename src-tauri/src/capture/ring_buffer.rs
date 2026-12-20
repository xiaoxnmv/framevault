use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bookmark {
    pub id: String,
    pub label: String,
    pub timestamp_ms: u64,
    pub created_at_iso: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SegmentPayload {
    pub index: u64,
    pub start_ms: u64,
    pub duration_ms: u64,
    pub video_bytes: Vec<u8>,
    pub game_audio_pcm: Vec<u8>,
    pub system_audio_pcm: Vec<u8>,
    pub mic_audio_pcm: Vec<u8>,
}

impl SegmentPayload {
    pub fn byte_size(&self) -> usize {
        self.video_bytes.len()
            + self.game_audio_pcm.len()
            + self.system_audio_pcm.len()
            + self.mic_audio_pcm.len()
    }
}

#[derive(Debug, Clone)]
enum SegmentStorage {
    InMemory(SegmentPayload),
    OnDisk(PathBuf),
}

#[derive(Debug, Clone)]
struct SegmentEntry {
    index: u64,
    start_ms: u64,
    duration_ms: u64,
    byte_size: usize,
    storage: SegmentStorage,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RingBufferStats {
    pub segment_count: usize,
    pub ram_segments: usize,
    pub disk_segments: usize,
    pub ram_used_bytes: usize,
    pub disk_used_bytes: usize,
    pub buffered_duration_ms: u64,
    pub max_duration_ms: u64,
    pub ram_budget_bytes: usize,
}

pub struct HybridRingBuffer {
    cache_dir: PathBuf,
    max_duration_ms: u64,
    ram_budget_bytes: usize,
    disk_spill_enabled: bool,
    entries: VecDeque<SegmentEntry>,
    bookmarks: Vec<Bookmark>,
    next_index: u64,
    ram_used_bytes: usize,
    disk_used_bytes: usize,
}

impl HybridRingBuffer {
    pub fn new(
        cache_dir: PathBuf,
        max_duration_seconds: u32,
        ram_budget_mb: u32,
        disk_spill_enabled: bool,
    ) -> Self {
        Self {
            cache_dir,
            max_duration_ms: (max_duration_seconds as u64) * 1000,
            ram_budget_bytes: (ram_budget_mb as usize) * 1024 * 1024,
            disk_spill_enabled,
            entries: VecDeque::new(),
            bookmarks: Vec::new(),
            next_index: 0,
            ram_used_bytes: 0,
            disk_used_bytes: 0,
        }
    }

    pub fn configure(
        &mut self,
        cache_dir: PathBuf,
        max_duration_seconds: u32,
        ram_budget_mb: u32,
        disk_spill_enabled: bool,
    ) {
        self.cache_dir = cache_dir;
        self.max_duration_ms = (max_duration_seconds as u64) * 1000;
        self.ram_budget_bytes = (ram_budget_mb as usize) * 1024 * 1024;
        self.disk_spill_enabled = disk_spill_enabled;
        self.enforce_limits();
    }

    pub fn push_segment(&mut self, mut payload: SegmentPayload) {
        let index = self.next_index;
        self.next_index += 1;
        payload.index = index;
        let size = payload.byte_size();
        let entry = SegmentEntry {
            index,
            start_ms: payload.start_ms,
            duration_ms: payload.duration_ms,
            byte_size: size,
            storage: SegmentStorage::InMemory(payload),
        };
        self.ram_used_bytes += size;
        self.entries.push_back(entry);
        self.enforce_limits();
    }

    pub fn add_bookmark(&mut self, bookmark: Bookmark) {
        self.bookmarks.push(bookmark);
    }

    pub fn stats(&self) -> RingBufferStats {
        let ram_segments = self
            .entries
            .iter()
            .filter(|e| matches!(e.storage, SegmentStorage::InMemory(_)))
            .count();
        let disk_segments = self.entries.len().saturating_sub(ram_segments);
        let buffered_duration_ms = self.entries.iter().map(|e| e.duration_ms).sum();
        RingBufferStats {
            segment_count: self.entries.len(),
            ram_segments,
            disk_segments,
            ram_used_bytes: self.ram_used_bytes,
            disk_used_bytes: self.disk_used_bytes,
            buffered_duration_ms,
            max_duration_ms: self.max_duration_ms,
            ram_budget_bytes: self.ram_budget_bytes,
        }
    }

    /// Snapshot the most recent `target_duration_ms` worth of segments and bookmarks
    /// adjusted to relative timestamps starting from 0ms.
    pub fn snapshot_last(&self, target_duration_ms: u64) -> Result<(Vec<SegmentPayload>, Vec<Bookmark>, u64), String> {
        if self.entries.is_empty() {
            return Ok((Vec::new(), Vec::new(), 0));
        }

        let mut selected = Vec::new();
        let mut accumulated = 0u64;
        for entry in self.entries.iter().rev() {
            selected.push(entry);
            accumulated += entry.duration_ms;
            if accumulated >= target_duration_ms {
                break;
            }
        }
        selected.reverse();

        let clip_start_ms = selected.first().map(|e| e.start_ms).unwrap_or(0);
        let clip_end_ms = selected
            .last()
            .map(|e| e.start_ms + e.duration_ms)
            .unwrap_or(clip_start_ms);

        let mut payloads = Vec::with_capacity(selected.len());
        for entry in selected {
            let payload = match &entry.storage {
                SegmentStorage::InMemory(p) => p.clone(),
                SegmentStorage::OnDisk(path) => read_segment_from_disk(path)?,
            };
            payloads.push(payload);
        }

        let rel_bookmarks = self
            .bookmarks
            .iter()
            .filter(|b| b.timestamp_ms >= clip_start_ms && b.timestamp_ms <= clip_end_ms)
            .map(|b| Bookmark {
                id: b.id.clone(),
                label: b.label.clone(),
                timestamp_ms: b.timestamp_ms.saturating_sub(clip_start_ms),
                created_at_iso: b.created_at_iso.clone(),
            })
            .collect();

        Ok((payloads, rel_bookmarks, clip_end_ms.saturating_sub(clip_start_ms)))
    }

    pub fn clear(&mut self) {
        for entry in self.entries.drain(..) {
            if let SegmentStorage::OnDisk(path) = entry.storage {
                let _ = fs::remove_file(path);
            }
        }
        self.bookmarks.clear();
        self.ram_used_bytes = 0;
        self.disk_used_bytes = 0;
    }

    fn enforce_limits(&mut self) {
        // 1. Spill oldest in-memory segments to disk when RAM budget is exceeded.
        if self.disk_spill_enabled {
            while self.ram_used_bytes > self.ram_budget_bytes {
                let Some(pos) = self
                    .entries
                    .iter()
                    .position(|e| matches!(e.storage, SegmentStorage::InMemory(_)))
                else {
                    break;
                };

                let spill_path = self
                    .cache_dir
                    .join(format!("seg_{:06}.bin", self.entries[pos].index));
                let entry = &mut self.entries[pos];
                if let SegmentStorage::InMemory(payload) = &entry.storage {
                    if write_segment_to_disk(&spill_path, payload).is_ok() {
                        let sz = entry.byte_size;
                        self.ram_used_bytes = self.ram_used_bytes.saturating_sub(sz);
                        self.disk_used_bytes += sz;
                        entry.storage = SegmentStorage::OnDisk(spill_path);
                    } else {
                        // Disk write failed; drop oldest entry to stay within RAM budget.
                        if let Some(dropped) = self.entries.pop_front() {
                            self.ram_used_bytes = self.ram_used_bytes.saturating_sub(dropped.byte_size);
                        }
                    }
                }
            }
        } else {
            while self.ram_used_bytes > self.ram_budget_bytes {
                if let Some(dropped) = self.entries.pop_front() {
                    self.ram_used_bytes = self.ram_used_bytes.saturating_sub(dropped.byte_size);
                } else {
                    break;
                }
            }
        }

        // 2. Evict oldest segments exceeding max replay duration.
        let mut total_ms: u64 = self.entries.iter().map(|e| e.duration_ms).sum();
        while total_ms > self.max_duration_ms {
            let Some(oldest) = self.entries.pop_front() else {
                break;
            };
            total_ms = total_ms.saturating_sub(oldest.duration_ms);
            match oldest.storage {
                SegmentStorage::InMemory(_) => {
                    self.ram_used_bytes = self.ram_used_bytes.saturating_sub(oldest.byte_size);
                }
                SegmentStorage::OnDisk(path) => {
                    self.disk_used_bytes = self.disk_used_bytes.saturating_sub(oldest.byte_size);
                    let _ = fs::remove_file(path);
                }
            }
        }

        if let Some(first_ms) = self.entries.front().map(|e| e.start_ms) {
            self.bookmarks.retain(|b| b.timestamp_ms >= first_ms);
        }
    }
}

impl Drop for HybridRingBuffer {
    fn drop(&mut self) {
        self.clear();
    }
}

fn write_segment_to_disk(path: &Path, payload: &SegmentPayload) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("创建缓存目录失败: {e}"))?;
    }
    let encoded = serde_json::to_vec(payload).map_err(|e| format!("序列化分片失败: {e}"))?;
    fs::write(path, encoded).map_err(|e| format!("写入缓存分片失败: {e}"))
}

fn read_segment_from_disk(path: &Path) -> Result<SegmentPayload, String> {
    let raw = fs::read(path).map_err(|e| format!("读取缓存分片失败: {e}"))?;
    serde_json::from_slice(&raw).map_err(|e| format!("解析缓存分片失败: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_seg(start_ms: u64, duration_ms: u64, size: usize) -> SegmentPayload {
        SegmentPayload {
            index: 0,
            start_ms,
            duration_ms,
            video_bytes: vec![1u8; size],
            game_audio_pcm: Vec::new(),
            system_audio_pcm: Vec::new(),
            mic_audio_pcm: Vec::new(),
        }
    }

    #[test]
    fn spills_oldest_segments_to_disk_when_ram_budget_exceeded() {
        let tmp = tempfile::tempdir().unwrap();
        let mut rb = HybridRingBuffer::new(tmp.path().to_path_buf(), 60, 1, true);
        rb.ram_budget_bytes = 1024;

        rb.push_segment(make_seg(0, 2000, 600));
        rb.push_segment(make_seg(2000, 2000, 600));
        rb.push_segment(make_seg(4000, 2000, 300));

        let stats = rb.stats();
        assert_eq!(stats.segment_count, 3);
        assert_eq!(stats.disk_segments, 1);
        assert_eq!(stats.ram_segments, 2);
        assert!(stats.ram_used_bytes <= 1024);

        let (snapped, _, dur) = rb.snapshot_last(6000).unwrap();
        assert_eq!(snapped.len(), 3);
        assert_eq!(dur, 6000);
        assert_eq!(snapped[0].video_bytes.len(), 600);
    }

    #[test]
    fn evicts_beyond_max_duration_and_shifts_bookmarks() {
        let tmp = tempfile::tempdir().unwrap();
        let mut rb = HybridRingBuffer::new(tmp.path().to_path_buf(), 4, 1, true);

        rb.push_segment(make_seg(0, 2000, 100));
        rb.push_segment(make_seg(2000, 2000, 100));
        rb.add_bookmark(Bookmark {
            id: "b1".into(),
            label: "高光".into(),
            timestamp_ms: 3500,
            created_at_iso: "2026-12-21T00:00:00Z".into(),
        });
        rb.push_segment(make_seg(4000, 2000, 100));

        let stats = rb.stats();
        assert_eq!(stats.buffered_duration_ms, 4000);
        let (_, bms, _) = rb.snapshot_last(4000).unwrap();
        assert_eq!(bms.len(), 1);
        assert_eq!(bms[0].timestamp_ms, 1500);
    }
}
