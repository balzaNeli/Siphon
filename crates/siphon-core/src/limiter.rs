use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::sync::Notify;
use tokio::time::Instant;

struct Bucket {
    tokens: f64,
    limit: Option<u64>,
    last_refill: Instant,
}

struct Inner {
    bucket: Mutex<Bucket>,
    notify: Notify,
    /// Cached limit (`0` = unlimited) so the hot path never takes the bucket lock
    /// when no limit is configured.
    limit: AtomicU64,
}

/// Token bucket shared by every connection of a download session.
/// Capacity equals one second of traffic; `None` means unlimited.
#[derive(Clone)]
pub struct SpeedLimiter {
    inner: Arc<Inner>,
}

impl SpeedLimiter {
    pub fn new(limit: Option<u64>) -> Self {
        let limit = normalize(limit);
        Self {
            inner: Arc::new(Inner {
                bucket: Mutex::new(Bucket {
                    tokens: limit.map(|l| l as f64).unwrap_or(0.0),
                    limit,
                    last_refill: Instant::now(),
                }),
                notify: Notify::new(),
                limit: AtomicU64::new(limit.unwrap_or(0)),
            }),
        }
    }

    pub async fn acquire(&self, mut bytes: u64) {
        enum Outcome {
            Consumed(u64),
            Wait(Duration),
        }

        // Unlimited is the default: skip the mutex entirely on the byte path.
        if bytes == 0 || self.inner.limit.load(Ordering::Relaxed) == 0 {
            return;
        }
        while bytes > 0 {
            let notified = self.inner.notify.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();

            let outcome = {
                let mut bucket = self.inner.bucket.lock().unwrap_or_else(crate::recover_lock);
                let Some(limit) = bucket.limit else {
                    return;
                };
                let now = Instant::now();
                let elapsed = now.saturating_duration_since(bucket.last_refill);
                bucket.last_refill = now;
                bucket.tokens =
                    (bucket.tokens + elapsed.as_secs_f64() * limit as f64).min(limit as f64);
                // Never ask for more than one second of bandwidth at a time.
                let want = bytes.min(limit);
                if bucket.tokens >= want as f64 {
                    bucket.tokens -= want as f64;
                    Outcome::Consumed(want)
                } else {
                    let missing = want as f64 - bucket.tokens;
                    Outcome::Wait(Duration::from_secs_f64(missing / limit as f64))
                }
            };

            match outcome {
                Outcome::Consumed(want) => bytes -= want,
                Outcome::Wait(wait) => {
                    tokio::select! {
                        _ = tokio::time::sleep(wait) => {}
                        _ = &mut notified => {}
                    }
                }
            }
        }
    }

    /// Bytes per second currently allowed; `None` when unlimited.
    pub fn limit(&self) -> Option<u64> {
        match self.inner.limit.load(Ordering::Relaxed) {
            0 => None,
            limit => Some(limit),
        }
    }

    pub fn set_limit(&self, limit: Option<u64>) {
        let limit = normalize(limit);
        {
            let mut bucket = self.inner.bucket.lock().unwrap_or_else(crate::recover_lock);
            let was_unlimited = bucket.limit.is_none();
            bucket.limit = limit;
            bucket.last_refill = Instant::now();
            if let Some(limit) = limit {
                bucket.tokens = if was_unlimited {
                    limit as f64
                } else {
                    bucket.tokens.min(limit as f64)
                };
            }
        }
        // Publish after the bucket so a reader that sees a limit always finds it set.
        self.inner
            .limit
            .store(limit.unwrap_or(0), Ordering::Relaxed);
        self.inner.notify.notify_waiters();
    }
}

fn normalize(limit: Option<u64>) -> Option<u64> {
    limit.filter(|limit| *limit > 0)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[tokio::test(start_paused = true)]
    async fn waits_proportionally_to_limit() {
        let limiter = SpeedLimiter::new(Some(1000));
        limiter.acquire(1000).await; // burst inicial: imediato
        let start = tokio::time::Instant::now();
        limiter.acquire(500).await;
        assert_eq!(start.elapsed(), Duration::from_millis(500));
    }

    #[tokio::test(start_paused = true)]
    async fn acquires_more_than_the_bucket_capacity() {
        let limiter = SpeedLimiter::new(Some(1000));
        let start = tokio::time::Instant::now();
        let result = tokio::time::timeout(Duration::from_secs(5), limiter.acquire(2500)).await;
        assert!(result.is_ok(), "acquire travou com bytes > limite");
        // 2500 B a 1000 B/s = 2,5 s; o burst inicial de 1 s desconta 1000 B → 1,5 s.
        assert_eq!(start.elapsed(), Duration::from_millis(1500));
    }

    #[tokio::test(start_paused = true)]
    async fn removing_the_limit_releases_waiters() {
        let limiter = SpeedLimiter::new(Some(1000));
        limiter.acquire(1000).await;
        let l = limiter.clone();
        let waiter = tokio::spawn(async move { l.acquire(1000).await });
        limiter.set_limit(None);
        waiter.await.unwrap(); // sem avançar o tempo
    }
}

#[test]
fn recovers_after_bucket_panic() {
    let limiter = SpeedLimiter::new(None);
    let copy = limiter.clone();
    assert!(std::thread::spawn(move || {
        let _guard = copy.inner.bucket.lock().unwrap();
        panic!("simulate interrupted update");
    })
    .join()
    .is_err());
    limiter.set_limit(Some(512));
    assert_eq!(limiter.limit(), Some(512));
}
