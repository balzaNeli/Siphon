//! Turns yt-dlp's error output into an `EngineError` the queue knows how to treat.

use siphon_core::retry::{EngineError, ErrorKind};

/// Keeps the last lines of stderr, where yt-dlp prints its `ERROR:`.
#[derive(Debug, Default)]
pub struct StderrTail {
    lines: Vec<String>,
}

const KEEP: usize = 20;

impl StderrTail {
    pub fn push(&mut self, line: &str) {
        if self.lines.len() == KEEP {
            self.lines.remove(0);
        }
        self.lines.push(line.trim_end().to_string());
    }

    pub fn last_error(&self) -> Option<&str> {
        self.lines
            .iter()
            .rev()
            .find_map(|line| line.strip_prefix("ERROR:").map(str::trim))
    }

    /// The failure of a process that exited with `code`.
    pub fn into_error(self, code: Option<i32>) -> EngineError {
        match self.last_error() {
            Some(message) => classify(message),
            None => EngineError::new(
                ErrorKind::Server,
                match code {
                    Some(code) => format!("yt-dlp terminou com o código {code}"),
                    None => "yt-dlp foi encerrado".to_string(),
                },
            ),
        }
    }
}

pub fn classify(message: &str) -> EngineError {
    let lower = message.to_ascii_lowercase();
    let kind = if lower.starts_with("unsupported url:") {
        ErrorKind::UnsupportedUrl
    } else if lower.contains("http error 404") || lower.contains("404: not found") {
        ErrorKind::NotFound
    } else if lower.contains("http error 403") || lower.contains("sign in to confirm") {
        ErrorKind::Permission
    } else if lower.contains("no space left") {
        ErrorKind::DiskFull
    } else if lower.contains("http error 408")
        || lower.contains("http error 429")
        || lower.contains("http error 5")
        || lower.contains("timed out")
        || lower.contains("connection")
        || lower.contains("temporary failure in name resolution")
        || lower.contains("network is unreachable")
    {
        ErrorKind::Network
    } else {
        ErrorKind::Unsupported
    };
    EngineError::new(kind, message.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_common_failures() {
        assert_eq!(
            classify("[generic] x: HTTP Error 404: Not Found").kind,
            ErrorKind::NotFound
        );
        assert_eq!(
            classify("unable to download: HTTP Error 403: Forbidden").kind,
            ErrorKind::Permission
        );
        assert_eq!(
            classify("HTTP Error 503: Service Unavailable").kind,
            ErrorKind::Network
        );
        assert_eq!(
            classify("Connection reset by peer").kind,
            ErrorKind::Network
        );
        assert_eq!(
            classify("Unsupported URL: https://x").kind,
            ErrorKind::UnsupportedUrl
        );
        assert!(classify("Connection reset by peer").is_retryable());
    }

    #[test]
    fn retries_timeouts_rate_limits_and_abrupt_exits() {
        for message in [
            "HTTP Error 429: Too Many Requests",
            "HTTP Error 408: Request Timeout",
        ] {
            assert!(classify(message).is_retryable(), "{message}");
        }
        for code in [None, Some(1)] {
            assert!(StderrTail::default().into_error(code).is_retryable());
        }
    }

    #[test]
    fn reports_the_last_error_line() {
        let mut tail = StderrTail::default();
        tail.push("WARNING: something");
        tail.push("ERROR: first");
        tail.push("ERROR: [youtube] abc: Video unavailable");
        let error = tail.into_error(Some(1));
        assert_eq!(error.message, "[youtube] abc: Video unavailable");
    }

    #[test]
    fn exits_without_an_error_line_still_explain_themselves() {
        let error = StderrTail::default().into_error(Some(2));
        assert_eq!(error.message, "yt-dlp terminou com o código 2");
    }
}
