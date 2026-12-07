use std::path::PathBuf;

use url::Url;

use crate::chunk::ChunkRange;
use crate::protocol::{MediaFormat, Protocol};

pub type DownloadId = uuid::Uuid;

#[derive(Debug, Clone)]
pub struct DownloadSpec {
    pub id: DownloadId,
    pub url: Url,
    pub destination_dir: PathBuf,
    /// File (HTTP) or working folder (torrent, media) the engine writes to.
    pub filename: String,
    pub connections: u16,
    pub protocol: Protocol,
    /// Media captures only: the file to produce (`None` = best quality as is).
    pub media_format: Option<MediaFormat>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Probe {
    pub final_url: Url,
    pub filename: Option<String>,
    pub total_bytes: Option<u64>,
    pub supports_ranges: bool,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    /// Media type the server answered with, when it said one.
    pub content_type: Option<String>,
    pub protocol: Protocol,
}

/// A byte range `[start, end)` of a download.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chunk {
    pub index: u32,
    pub start: u64,
    pub end: u64,
    pub downloaded: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResumeState {
    pub total_bytes: u64,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    pub chunks: Vec<Chunk>,
}

#[derive(Debug, Clone)]
pub struct DownloadTask {
    pub spec: DownloadSpec,
    pub resume: Option<ResumeState>,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct EngineStats {
    pub steals: u32,
    pub retries: u32,
}

impl ResumeState {
    /// Byte ranges already on disk, merged and sorted.
    pub fn covered_ranges(&self) -> Vec<ChunkRange> {
        let mut ranges: Vec<ChunkRange> = self
            .chunks
            .iter()
            .filter(|chunk| chunk.downloaded > 0)
            .map(|chunk| ChunkRange {
                start: chunk.start.min(self.total_bytes),
                end: chunk
                    .start
                    .saturating_add(chunk.downloaded)
                    .min(self.total_bytes),
            })
            .filter(|range| range.start < range.end)
            .collect();
        ranges.sort_by_key(|range| range.start);
        let mut merged: Vec<ChunkRange> = Vec::with_capacity(ranges.len());
        for range in ranges {
            match merged.last_mut() {
                Some(last) if range.start <= last.end => last.end = last.end.max(range.end),
                _ => merged.push(range),
            }
        }
        merged
    }

    /// Every byte of `[0, total_bytes)` not yet on disk. Derived from coverage rather than
    /// from each chunk's own bounds, so gaps never recorded as chunks are still fetched.
    pub fn missing_ranges(&self) -> Vec<ChunkRange> {
        let mut missing = Vec::new();
        let mut cursor = 0u64;
        for range in self.covered_ranges() {
            if range.start > cursor {
                missing.push(ChunkRange {
                    start: cursor,
                    end: range.start,
                });
            }
            cursor = cursor.max(range.end);
        }
        if cursor < self.total_bytes {
            missing.push(ChunkRange {
                start: cursor,
                end: self.total_bytes,
            });
        }
        missing
    }

    pub fn covered_bytes(&self) -> u64 {
        self.covered_ranges()
            .iter()
            .map(|range| range.end - range.start)
            .sum()
    }

    /// Where a single sequential stream can continue, if the only missing bytes are the tail.
    pub fn sequential_offset(&self) -> Option<u64> {
        match self.missing_ranges().as_slice() {
            [] => Some(self.total_bytes),
            [tail] if tail.end == self.total_bytes => Some(tail.start),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(total: u64, chunks: &[(u64, u64, u64)]) -> ResumeState {
        ResumeState {
            total_bytes: total,
            etag: None,
            last_modified: None,
            chunks: chunks
                .iter()
                .enumerate()
                .map(|(index, &(start, end, downloaded))| Chunk {
                    index: index as u32,
                    start,
                    end,
                    downloaded,
                })
                .collect(),
        }
    }

    #[test]
    fn missing_ranges_include_gaps_never_recorded_as_chunks() {
        // Only the first half was ever recorded: the second half must still be fetched.
        let resume = state(100, &[(0, 50, 20)]);
        assert_eq!(
            resume.missing_ranges(),
            vec![ChunkRange {
                start: 20,
                end: 100
            }]
        );
    }

    #[test]
    fn missing_ranges_cover_holes_between_chunks() {
        let resume = state(100, &[(0, 50, 10), (50, 100, 10)]);
        assert_eq!(
            resume.missing_ranges(),
            vec![
                ChunkRange { start: 10, end: 50 },
                ChunkRange {
                    start: 60,
                    end: 100
                }
            ]
        );
        assert_eq!(resume.covered_bytes(), 20);
        assert_eq!(resume.sequential_offset(), None);
    }

    #[test]
    fn sequential_offset_only_for_a_contiguous_prefix() {
        assert_eq!(state(100, &[(0, 100, 40)]).sequential_offset(), Some(40));
        assert_eq!(state(100, &[(0, 40, 40)]).sequential_offset(), Some(40));
        assert_eq!(state(100, &[(0, 100, 100)]).sequential_offset(), Some(100));
    }
}
