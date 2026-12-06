use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Instant;

use crate::chunk::{split_remaining, ChunkRange};
use crate::types::Chunk;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WorkerId(pub u16);

#[derive(Debug, Clone, Copy)]
pub struct SchedulerConfig {
    pub min_chunk: u64,
    pub ewma_alpha: f64,
}

impl Default for SchedulerConfig {
    fn default() -> Self {
        Self {
            min_chunk: 1024 * 1024,
            ewma_alpha: 0.3,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Assignment {
    pub index: u32,
    pub start: u64,
    pub end: Arc<AtomicU64>,
    pub position: Arc<AtomicU64>,
}

#[derive(Debug)]
pub enum SchedulerAction {
    Assign(Assignment),
    Steal(Assignment),
    Idle,
}

struct ActiveWorker {
    assignment: Assignment,
    last_position: u64,
    last_report: Instant,
    speed_ewma: f64,
    has_sample: bool,
}

impl ActiveWorker {
    fn new(assignment: Assignment, now: Instant) -> Self {
        let start = assignment.start;
        Self {
            assignment,
            last_position: start,
            last_report: now,
            speed_ewma: 0.0,
            has_sample: false,
        }
    }
}

pub struct ChunkScheduler {
    config: SchedulerConfig,
    pending: VecDeque<(u32, ChunkRange)>,
    next_index: u32,
    active: HashMap<WorkerId, ActiveWorker>,
    completed: Vec<Chunk>,
}

impl ChunkScheduler {
    pub fn new(ranges: Vec<ChunkRange>, config: SchedulerConfig) -> Self {
        let pending: VecDeque<(u32, ChunkRange)> = ranges
            .into_iter()
            .enumerate()
            .map(|(i, range)| (i as u32, range))
            .collect();
        let next_index = pending.len() as u32;
        Self {
            config,
            pending,
            next_index,
            active: HashMap::new(),
            completed: Vec::new(),
        }
    }

    pub fn next(&mut self, worker: WorkerId, now: Instant) -> SchedulerAction {
        if self.active.contains_key(&worker) {
            return SchedulerAction::Idle;
        }
        if let Some((index, range)) = self.pending.pop_front() {
            let assignment = new_assignment(index, range);
            self.active
                .insert(worker, ActiveWorker::new(assignment.clone(), now));
            return SchedulerAction::Assign(assignment);
        }

        let Some(victim_id) = self.pick_victim() else {
            return SchedulerAction::Idle;
        };
        let stolen_range = {
            let victim = self.active.get(&victim_id).expect("victim is active");
            let end = victim.assignment.end.load(Ordering::SeqCst);
            let pos = victim.assignment.position.load(Ordering::SeqCst).min(end);
            let range = ChunkRange {
                start: victim.assignment.start,
                end,
            };
            match split_remaining(&range, pos, self.config.min_chunk) {
                Some((_kept, stolen)) => {
                    victim.assignment.end.store(stolen.start, Ordering::SeqCst);
                    stolen
                }
                None => return SchedulerAction::Idle,
            }
        };

        let index = self.next_index;
        self.next_index += 1;
        let assignment = new_assignment(index, stolen_range);
        self.active
            .insert(worker, ActiveWorker::new(assignment.clone(), now));
        SchedulerAction::Steal(assignment)
    }

    pub fn report(&mut self, worker: WorkerId, position: u64, now: Instant) {
        let alpha = self.config.ewma_alpha;
        let Some(active) = self.active.get_mut(&worker) else {
            return;
        };
        let end = active.assignment.end.load(Ordering::SeqCst);
        let pos = position.min(end).max(active.assignment.start);
        let elapsed = now.saturating_duration_since(active.last_report);
        if !elapsed.is_zero() {
            let delta = pos.saturating_sub(active.last_position);
            let instant = delta as f64 / elapsed.as_secs_f64();
            active.speed_ewma = if active.has_sample {
                alpha * instant + (1.0 - alpha) * active.speed_ewma
            } else {
                instant
            };
            active.has_sample = true;
            active.last_position = pos;
            active.last_report = now;
        }
        active.assignment.position.store(pos, Ordering::SeqCst);
    }

    pub fn finish(&mut self, worker: WorkerId) -> Option<Chunk> {
        let active = self.active.remove(&worker)?;
        let end = active.assignment.end.load(Ordering::SeqCst);
        let chunk = Chunk {
            index: active.assignment.index,
            start: active.assignment.start,
            end,
            downloaded: end - active.assignment.start,
        };
        self.completed.push(chunk.clone());
        Some(chunk)
    }

    /// Every range the scheduler knows, including ranges not yet assigned to a worker:
    /// dropping those would make a later resume skip them.
    pub fn snapshot(&self) -> Vec<Chunk> {
        let mut chunks = self.completed.clone();
        for (index, range) in &self.pending {
            chunks.push(Chunk {
                index: *index,
                start: range.start,
                end: range.end,
                downloaded: 0,
            });
        }
        for worker in self.active.values() {
            let end = worker.assignment.end.load(Ordering::SeqCst);
            let pos = worker.assignment.position.load(Ordering::SeqCst).min(end);
            chunks.push(Chunk {
                index: worker.assignment.index,
                start: worker.assignment.start,
                end,
                downloaded: pos.saturating_sub(worker.assignment.start),
            });
        }
        chunks.sort_by_key(|chunk| (chunk.start, chunk.index));
        chunks
    }

    /// Returns the unfinished part of every active assignment to the pending queue,
    /// keeping what was already written as completed. Used when all workers stop at once.
    pub fn requeue_active(&mut self) {
        let mut active: Vec<ActiveWorker> = self.active.drain().map(|(_, worker)| worker).collect();
        active.sort_by_key(|worker| worker.assignment.start);
        for worker in active.into_iter().rev() {
            let start = worker.assignment.start;
            let end = worker.assignment.end.load(Ordering::SeqCst);
            let pos = worker
                .assignment
                .position
                .load(Ordering::SeqCst)
                .clamp(start, end);
            if pos > start {
                self.completed.push(Chunk {
                    index: worker.assignment.index,
                    start,
                    end: pos,
                    downloaded: pos - start,
                });
            }
            if pos < end {
                let index = self.next_index;
                self.next_index += 1;
                self.pending
                    .push_front((index, ChunkRange { start: pos, end }));
            }
        }
    }

    pub fn is_done(&self) -> bool {
        self.pending.is_empty() && self.active.is_empty()
    }

    fn pick_victim(&self) -> Option<WorkerId> {
        let mut best: Option<(WorkerId, f64)> = None;
        for (id, worker) in &self.active {
            if !worker.has_sample {
                continue;
            }
            let end = worker.assignment.end.load(Ordering::Relaxed);
            let pos = worker.assignment.position.load(Ordering::Relaxed).min(end);
            if end - pos < self.config.min_chunk.saturating_mul(2) {
                continue;
            }
            let better = match &best {
                None => true,
                Some((best_id, best_speed)) => {
                    worker.speed_ewma < *best_speed
                        || (worker.speed_ewma == *best_speed && id < best_id)
                }
            };
            if better {
                best = Some((*id, worker.speed_ewma));
            }
        }
        best.map(|(id, _)| id)
    }
}

fn new_assignment(index: u32, range: ChunkRange) -> Assignment {
    Assignment {
        index,
        start: range.start,
        end: Arc::new(AtomicU64::new(range.end)),
        position: Arc::new(AtomicU64::new(range.start)),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;
    use std::time::{Duration, Instant};

    use crate::chunk::ChunkRange;

    use super::*;

    #[test]
    fn assigns_pending_chunks_before_stealing() {
        let t0 = Instant::now();
        let mut s = ChunkScheduler::new(
            vec![
                ChunkRange {
                    start: 0,
                    end: 4 << 20,
                },
                ChunkRange {
                    start: 4 << 20,
                    end: 8 << 20,
                },
            ],
            SchedulerConfig::default(),
        );
        let SchedulerAction::Assign(a) = s.next(WorkerId(0), t0) else {
            panic!("expected assign")
        };
        let SchedulerAction::Assign(b) = s.next(WorkerId(1), t0) else {
            panic!("expected assign")
        };
        assert_eq!((a.index, b.index), (0, 1));
        assert_eq!((a.start, b.start), (0, 4 << 20));
    }

    #[test]
    fn steals_half_of_the_slowest_remaining_chunk() {
        let t0 = Instant::now();
        let mut s = ChunkScheduler::new(
            vec![ChunkRange {
                start: 0,
                end: 8 << 20,
            }],
            SchedulerConfig::default(),
        );
        let SchedulerAction::Assign(a) = s.next(WorkerId(0), t0) else {
            panic!("expected assign")
        };
        assert_eq!(a.end.load(Ordering::SeqCst), 8 << 20);
        assert!(matches!(s.next(WorkerId(1), t0), SchedulerAction::Idle));
        s.report(WorkerId(0), 1 << 20, t0 + Duration::from_secs(1));
        let SchedulerAction::Steal(stolen) = s.next(WorkerId(1), t0 + Duration::from_secs(1))
        else {
            panic!("expected steal")
        };
        assert_eq!(stolen.start, 4_718_592); // 1 MiB baixado + metade dos 7 MiB restantes
        assert_eq!(stolen.end.load(Ordering::SeqCst), 8 << 20);
        assert_eq!(a.end.load(Ordering::SeqCst), 4_718_592);
    }

    #[test]
    fn refuses_to_steal_below_two_minimum_chunks() {
        let t0 = Instant::now();
        let mut s = ChunkScheduler::new(
            vec![ChunkRange {
                start: 0,
                end: 2_500_000,
            }],
            SchedulerConfig::default(),
        );
        let _ = s.next(WorkerId(0), t0);
        s.report(WorkerId(0), 1_000_000, t0 + Duration::from_secs(1));
        assert!(matches!(
            s.next(WorkerId(1), t0 + Duration::from_secs(1)),
            SchedulerAction::Idle
        ));
    }

    #[test]
    fn snapshot_reflects_completed_bytes_and_keeps_split_chunks_separate() {
        let t0 = Instant::now();
        let mut s = ChunkScheduler::new(
            vec![ChunkRange {
                start: 0,
                end: 8 << 20,
            }],
            SchedulerConfig::default(),
        );
        let SchedulerAction::Assign(a) = s.next(WorkerId(0), t0) else {
            panic!("expected assign")
        };
        s.report(WorkerId(0), 2 << 20, t0 + Duration::from_secs(1));
        let SchedulerAction::Steal(_) = s.next(WorkerId(1), t0 + Duration::from_secs(1)) else {
            panic!("expected steal")
        };
        let snap = s.snapshot();
        assert_eq!(snap.len(), 2);
        assert_eq!(snap.iter().map(|c| c.end - c.start).sum::<u64>(), 8 << 20);
        assert_eq!(a.end.load(Ordering::SeqCst), 5 << 20); // 2 MiB + 3 MiB
        s.report(WorkerId(0), 5 << 20, t0 + Duration::from_secs(2));
        s.finish(WorkerId(0));
        s.report(WorkerId(1), 8 << 20, t0 + Duration::from_secs(2));
        s.finish(WorkerId(1));
        assert!(s.is_done());
        assert_eq!(
            s.snapshot().iter().map(|c| c.downloaded).sum::<u64>(),
            8 << 20
        );
    }

    #[test]
    fn snapshot_includes_unassigned_ranges() {
        let s = ChunkScheduler::new(
            vec![
                ChunkRange { start: 0, end: 10 },
                ChunkRange { start: 10, end: 20 },
            ],
            SchedulerConfig::default(),
        );
        let snapshot = s.snapshot();
        assert_eq!(snapshot.len(), 2);
        assert!(snapshot.iter().all(|chunk| chunk.downloaded == 0));
    }

    #[test]
    fn requeue_active_keeps_progress_and_returns_the_rest() {
        let t0 = Instant::now();
        let mut s = ChunkScheduler::new(
            vec![ChunkRange { start: 0, end: 100 }],
            SchedulerConfig {
                min_chunk: 10,
                ..Default::default()
            },
        );
        let SchedulerAction::Assign(assignment) = s.next(WorkerId(0), t0) else {
            panic!("expected assignment");
        };
        assignment.position.store(30, Ordering::SeqCst);
        s.requeue_active();
        let snapshot = s.snapshot();
        assert_eq!(snapshot.len(), 2);
        assert_eq!(
            (snapshot[0].start, snapshot[0].end, snapshot[0].downloaded),
            (0, 30, 30)
        );
        assert_eq!(
            (snapshot[1].start, snapshot[1].end, snapshot[1].downloaded),
            (30, 100, 0)
        );
        let SchedulerAction::Assign(next) = s.next(WorkerId(1), t0) else {
            panic!("expected the requeued range");
        };
        assert_eq!(next.start, 30);
    }
}
