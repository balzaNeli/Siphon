/// A byte range `[start, end)` of a download.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChunkRange {
    pub start: u64,
    pub end: u64,
}

/// Splits `total_bytes` into at most `connections` contiguous parts, never below `min_chunk`
/// (except when the whole resource is smaller than one minimum chunk).
pub fn plan_initial(total_bytes: u64, connections: u16, min_chunk: u64) -> Vec<ChunkRange> {
    if total_bytes == 0 {
        return Vec::new();
    }
    let min_chunk = min_chunk.max(1);
    let max_parts = (total_bytes / min_chunk).max(1);
    let parts = u64::from(connections.max(1)).min(max_parts);
    let base = total_bytes / parts;

    let mut ranges = Vec::with_capacity(parts as usize);
    let mut start = 0u64;
    for i in 0..parts {
        let end = if i + 1 == parts {
            total_bytes
        } else {
            start + base
        };
        ranges.push(ChunkRange { start, end });
        start = end;
    }
    ranges
}

/// Halves what is left of `range` from `current_pos`.
/// Returns `(kept, stolen)` where `kept` keeps the original start and the stolen half is the tail.
pub fn split_remaining(
    range: &ChunkRange,
    current_pos: u64,
    min_chunk: u64,
) -> Option<(ChunkRange, ChunkRange)> {
    let pos = current_pos.clamp(range.start, range.end);
    let remaining = range.end - pos;
    let min_chunk = min_chunk.max(1);
    if remaining < min_chunk.saturating_mul(2) {
        return None;
    }
    let mid = pos + remaining / 2;
    Some((
        ChunkRange {
            start: range.start,
            end: mid,
        },
        ChunkRange {
            start: mid,
            end: range.end,
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_plan_covers_total_without_gaps() {
        let ranges = plan_initial(10_000, 4, 1024);
        assert_eq!(ranges.len(), 4);
        assert_eq!(ranges.first().unwrap().start, 0);
        assert_eq!(ranges.last().unwrap().end, 10_000);
        for pair in ranges.windows(2) {
            assert_eq!(pair[0].end, pair[1].start);
        }
    }

    #[test]
    fn reduces_connections_when_total_is_small() {
        assert_eq!(plan_initial(1500, 8, 1024).len(), 1);
        assert_eq!(plan_initial(5000, 8, 1024).len(), 4);
    }

    #[test]
    fn splits_only_when_remaining_fits_two_minimums() {
        let r = ChunkRange {
            start: 0,
            end: 4096,
        };
        assert_eq!(
            split_remaining(&r, 0, 1024),
            Some((
                ChunkRange {
                    start: 0,
                    end: 2048
                },
                ChunkRange {
                    start: 2048,
                    end: 4096
                }
            ))
        );
        assert_eq!(split_remaining(&r, 3072, 1024), None);
    }

    #[test]
    fn handles_sizes_above_4_gib() {
        let total = 12 * 1024 * 1024 * 1024u64;
        let ranges = plan_initial(total, 8, 1024 * 1024);
        assert_eq!(ranges.iter().map(|r| r.end - r.start).sum::<u64>(), total);
    }
}
