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
            }),
        }
    }

    pub async fn acquire(&self, bytes: u64) {
        if bytes == 0 {
            return;
        }
        loop {
            let notified = self.inner.notify.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();

            let wait = {
                let mut bucket = self.inner.bucket.lock().expect("speed limiter poisoned");
                let Some(limit) = bucket.limit else {
                    return;
                };
                let now = Instant::now();
                let elapsed = now.saturating_duration_since(bucket.last_refill);
                bucket.last_refill = now;
                bucket.tokens =
                    (bucket.tokens + elapsed.as_secs_f64() * limit as f64).min(limit as f64);
                if bucket.tokens >= bytes as f64 {
                    bucket.tokens -= bytes as f64;
                    return;
                }
                let missing = bytes as f64 - bucket.tokens;
                Duration::from_secs_f64(missing / limit as f64)
            };

            tokio::select! {
                _ = tokio::time::sleep(wait) => {}
                _ = &mut notified => {}
            }
        }
    }

    pub fn set_limit(&self, limit: Option<u64>) {
        let limit = normalize(limit);
        {
            let mut bucket = self.inner.bucket.lock().expect("speed limiter poisoned");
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
    async fn removing_the_limit_releases_waiters() {
        let limiter = SpeedLimiter::new(Some(1000));
        limiter.acquire(1000).await;
        let l = limiter.clone();
        let waiter = tokio::spawn(async move { l.acquire(1000).await });
        limiter.set_limit(None);
        waiter.await.unwrap(); // sem avançar o tempo
    }
}
