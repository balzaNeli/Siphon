//! One yt-dlp download process: progress from stdout, the error from stderr, stopped by
//! killing it (yt-dlp resumes its `.part` files on the next run).

use std::ffi::OsString;
use std::path::PathBuf;
use std::process::Stdio;

use siphon_core::engine::{DownloadControl, DownloadOutcome, EngineEvent, ProgressListener};
use siphon_core::retry::{EngineError, ErrorKind};
use siphon_core::state::DownloadState;
use siphon_core::types::EngineStats;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::watch;

use crate::failure::StderrTail;
use crate::progress::{ProgressLine, ProgressTracker};
use crate::tools::hide_console;

pub(crate) struct Capture {
    pub program: PathBuf,
    pub args: Vec<OsString>,
}

impl Capture {
    pub fn spawn(&self) -> Result<Child, EngineError> {
        let mut command = Command::new(&self.program);
        command
            .args(&self.args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        hide_console(&mut command);
        command.spawn().map_err(|error| {
            EngineError::new(
                ErrorKind::Unsupported,
                format!(
                    "não foi possível executar {}: {error}",
                    self.program.display()
                ),
            )
        })
    }
}

pub(crate) async fn run(
    mut child: Child,
    listener: ProgressListener,
    mut control: watch::Receiver<Option<DownloadControl>>,
) -> Result<DownloadOutcome, EngineError> {
    let stdout = child.stdout.take().expect("stdout is piped");
    let stderr = child.stderr.take().expect("stderr is piped");
    let stderr_task = tokio::spawn(async move {
        let mut tail = StderrTail::default();
        let mut lines = BufReader::new(stderr).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            tail.push(&line);
        }
        tail
    });

    listener(EngineEvent::State(DownloadState::Downloading));
    let mut tracker = ProgressTracker::default();
    let mut reported_total = None;
    let mut lines = BufReader::new(stdout).lines();
    let mut stdout_open = true;
    let status = loop {
        tokio::select! {
            line = lines.next_line(), if stdout_open => match line {
                Ok(Some(line)) => {
                    if let Some(progress) = ProgressLine::parse(&line) {
                        tracker.record(&progress);
                        report(&listener, &tracker, &mut reported_total);
                    }
                }
                // Output closed: the process is finishing (post-processing, merge).
                Ok(None) | Err(_) => stdout_open = false,
            },
            status = child.wait(), if !stdout_open => break status,
            stop = stopped(&mut control) => {
                stop_process(&mut child).await;
                return Ok(outcome(stop, tracker.downloaded()));
            }
        }
    };

    let status =
        status.map_err(|error| EngineError::new(ErrorKind::Storage, format!("yt-dlp: {error}")))?;
    if status.success() {
        return Ok(outcome(DownloadState::Completed, tracker.downloaded()));
    }
    let tail = stderr_task.await.unwrap_or_default();
    Err(tail.into_error(status.code()))
}

fn report(listener: &ProgressListener, tracker: &ProgressTracker, reported: &mut Option<u64>) {
    if let Some(total) = tracker.known_total() {
        if reported.is_none_or(|previous| total > previous) {
            *reported = Some(total);
            listener(EngineEvent::Metadata {
                total_bytes: Some(total),
            });
        }
    }
    listener(EngineEvent::Progress {
        downloaded_bytes: tracker.downloaded(),
        active_connections: 1,
    });
}

/// Waits for a pause or cancel; a new url means nothing to a capture.
async fn stopped(control: &mut watch::Receiver<Option<DownloadControl>>) -> DownloadState {
    loop {
        if control.changed().await.is_err() {
            return DownloadState::Paused;
        }
        match *control.borrow_and_update() {
            Some(DownloadControl::Pause) => return DownloadState::Paused,
            Some(DownloadControl::Cancel) => return DownloadState::Cancelled,
            Some(DownloadControl::UpdateUrl(_)) | None => {}
        }
    }
}

async fn stop_process(child: &mut Child) {
    if let Err(error) = child.kill().await {
        eprintln!("siphon: could not stop yt-dlp: {error}");
    }
}

fn outcome(state: DownloadState, downloaded_bytes: u64) -> DownloadOutcome {
    DownloadOutcome {
        downloaded_bytes,
        state,
        resume: None,
        stats: EngineStats::default(),
    }
}
