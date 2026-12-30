use std::time::Duration;

use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    Network,
    Timeout,
    Server,
    AuthExpired,
    NotFound,
    DiskFull,
    Permission,
    InvalidUrl,
    ResourceChanged,
    /// Local I/O failure that retrying the network will not fix.
    Storage,
    /// No available engine can download this source, or a required tool is missing.
    Unsupported,
    /// The media extractor explicitly declined this URL. HTTP may still serve the page.
    UnsupportedUrl,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{message}")]
pub struct EngineError {
    pub kind: ErrorKind,
    pub message: String,
}

impl EngineError {
    pub fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }

    pub fn is_retryable(&self) -> bool {
        matches!(
            self.kind,
            ErrorKind::Network | ErrorKind::Timeout | ErrorKind::Server
        )
    }
}

pub fn classify_status(status: u16) -> ErrorKind {
    match status {
        401 | 403 | 410 => ErrorKind::AuthExpired,
        404 => ErrorKind::NotFound,
        416 => ErrorKind::ResourceChanged,
        408 => ErrorKind::Timeout,
        500..=599 => ErrorKind::Server,
        _ => ErrorKind::Network,
    }
}

#[derive(Debug, Clone)]
pub struct Backoff {
    attempt: u32,
    base: Duration,
    cap: Duration,
}

impl Backoff {
    pub fn new(base: Duration, cap: Duration) -> Self {
        Self {
            attempt: 0,
            base,
            cap,
        }
    }

    /// Full-jitter delay: `min(cap, base · 2^attempt) · jitter`, with `jitter` clamped to `[0, 1]`.
    pub fn next_delay(&mut self, jitter: f64) -> Duration {
        let factor = 1u32.checked_shl(self.attempt).unwrap_or(u32::MAX);
        self.attempt = self.attempt.saturating_add(1);
        let ceiling = self.base.saturating_mul(factor).min(self.cap);
        ceiling.mul_f64(jitter.clamp(0.0, 1.0))
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn retries_only_transient_errors() {
        assert!(EngineError::new(ErrorKind::Timeout, "t").is_retryable());
        assert!(EngineError::new(ErrorKind::Server, "500").is_retryable());
        assert!(!EngineError::new(ErrorKind::AuthExpired, "403").is_retryable());
        assert!(!EngineError::new(ErrorKind::DiskFull, "x").is_retryable());
        assert!(!EngineError::new(ErrorKind::Storage, "x").is_retryable());
    }

    #[test]
    fn maps_http_status_to_error_kind() {
        assert_eq!(classify_status(410), ErrorKind::AuthExpired);
        assert_eq!(classify_status(404), ErrorKind::NotFound);
        assert_eq!(classify_status(503), ErrorKind::Server);
        assert_eq!(classify_status(408), ErrorKind::Timeout);
        assert_eq!(classify_status(416), ErrorKind::ResourceChanged);
    }

    #[test]
    fn backs_off_exponentially_up_to_cap() {
        let mut b = Backoff::new(Duration::from_millis(500), Duration::from_secs(60));
        assert_eq!(b.next_delay(1.0), Duration::from_millis(500));
        assert_eq!(b.next_delay(1.0), Duration::from_secs(1));
        assert_eq!(b.next_delay(0.5), Duration::from_secs(1));
        for _ in 0..20 {
            b.next_delay(1.0);
        }
        assert_eq!(b.next_delay(1.0), Duration::from_secs(60));
    }
}
