use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DownloadState {
    Queued,
    Probing,
    Downloading,
    Paused,
    Retrying,
    AwaitingUrl,
    Verifying,
    Completed,
    Failed,
    Cancelled,
}

impl DownloadState {
    pub const ALL: [DownloadState; 10] = [
        Self::Queued,
        Self::Probing,
        Self::Downloading,
        Self::Paused,
        Self::Retrying,
        Self::AwaitingUrl,
        Self::Verifying,
        Self::Completed,
        Self::Failed,
        Self::Cancelled,
    ];

    pub fn can_transition_to(self, next: Self) -> bool {
        use DownloadState::*;
        let allowed: &[Self] = match self {
            Queued => &[Probing, Cancelled],
            Probing => &[Downloading, Retrying, AwaitingUrl, Failed, Cancelled],
            Downloading => &[
                Paused,
                Retrying,
                AwaitingUrl,
                Verifying,
                Completed,
                Failed,
                Cancelled,
            ],
            Paused => &[Downloading, Cancelled],
            Retrying => &[Downloading, AwaitingUrl, Failed, Cancelled],
            AwaitingUrl => &[Downloading, Cancelled],
            Verifying => &[Completed, Failed],
            Completed | Failed | Cancelled => &[],
        };
        allowed.contains(&next)
    }

    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Completed | Self::Failed | Self::Cancelled)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Probing => "probing",
            Self::Downloading => "downloading",
            Self::Paused => "paused",
            Self::Retrying => "retrying",
            Self::AwaitingUrl => "awaiting_url",
            Self::Verifying => "verifying",
            Self::Completed => "completed",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
        }
    }
}

impl fmt::Display for DownloadState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
#[error("invalid download state: {0}")]
pub struct ParseStateError(pub String);

impl FromStr for DownloadState {
    type Err = ParseStateError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .iter()
            .copied()
            .find(|state| state.as_str() == s)
            .ok_or_else(|| ParseStateError(s.to_string()))
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
#[error("invalid transition: {from:?} -> {to:?}")]
pub struct InvalidTransition {
    pub from: DownloadState,
    pub to: DownloadState,
}

#[derive(Debug, Clone)]
pub struct StateMachine {
    state: DownloadState,
}

impl StateMachine {
    pub fn new(initial: DownloadState) -> Self {
        Self { state: initial }
    }

    pub fn state(&self) -> DownloadState {
        self.state
    }

    pub fn transition(&mut self, next: DownloadState) -> Result<(), InvalidTransition> {
        if self.state.can_transition_to(next) {
            self.state = next;
            Ok(())
        } else {
            Err(InvalidTransition {
                from: self.state,
                to: next,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use std::str::FromStr;

    use super::*;

    #[test]
    fn queued_only_starts_or_cancels() {
        assert!(DownloadState::Queued.can_transition_to(DownloadState::Probing));
        assert!(DownloadState::Queued.can_transition_to(DownloadState::Cancelled));
        assert!(!DownloadState::Queued.can_transition_to(DownloadState::Completed));
    }

    #[test]
    fn terminal_states_never_transition() {
        for s in [
            DownloadState::Completed,
            DownloadState::Failed,
            DownloadState::Cancelled,
        ] {
            assert!(s.is_terminal());
            assert!(!s.can_transition_to(DownloadState::Downloading));
        }
    }

    #[test]
    fn state_strings_roundtrip_and_serialize_camel_case() {
        for s in DownloadState::ALL {
            assert_eq!(DownloadState::from_str(s.as_str()).unwrap(), s);
        }
        assert_eq!(
            serde_json::to_string(&DownloadState::AwaitingUrl).unwrap(),
            "\"awaitingUrl\""
        );
    }
}
