use std::process::Stdio;
use std::sync::{Arc, RwLock};
use std::time::Duration;

use async_trait::async_trait;
use siphon_core::engine::{DownloadEngine, DownloadHandle, EngineCapabilities, ProgressListener};
use siphon_core::limiter::SpeedLimiter;
use siphon_core::protocol::Protocol;
use siphon_core::retry::{EngineError, ErrorKind};
use siphon_core::types::{DownloadTask, Probe};
use tokio::process::Command;
use tokio::sync::watch;
use url::Url;

use crate::args;
use crate::capture::{run, Capture};
use crate::failure::StderrTail;
use crate::info::MediaInfo;
use crate::tools::{hide_console, MediaTools, ToolPaths, ToolStatus};

const PROBE_TIMEOUT: Duration = Duration::from_secs(90);

/// Captures video and audio from pages yt-dlp supports, merging streams with FFmpeg.
pub struct MediaEngine {
    paths: RwLock<ToolPaths>,
    limiter: Option<Arc<SpeedLimiter>>,
}

impl MediaEngine {
    pub fn new(paths: ToolPaths) -> Self {
        Self {
            paths: RwLock::new(paths),
            limiter: None,
        }
    }

    /// Captures follow the global speed limit in effect when they start.
    pub fn with_limiter(mut self, limiter: Arc<SpeedLimiter>) -> Self {
        self.limiter = Some(limiter);
        self
    }

    /// Applies tool paths changed in the settings to the next probes and captures.
    pub fn configure(&self, paths: ToolPaths) {
        *self.paths.write().unwrap_or_else(siphon_core::recover_lock) = paths;
    }

    pub async fn status(&self) -> ToolStatus {
        let paths = self
            .paths
            .read()
            .unwrap_or_else(siphon_core::recover_lock)
            .clone();
        paths.status().await
    }

    fn tools(&self) -> Result<MediaTools, EngineError> {
        self.paths
            .read()
            .unwrap_or_else(siphon_core::recover_lock)
            .resolve()
    }

    async fn describe(&self, url: &Url) -> Result<MediaInfo, EngineError> {
        let tools = self.tools()?;
        let mut command = Command::new(&tools.yt_dlp);
        command
            .args(args::probe(&tools, url))
            .stdin(Stdio::null())
            .kill_on_drop(true);
        hide_console(&mut command);
        let output = tokio::time::timeout(PROBE_TIMEOUT, command.output())
            .await
            .map_err(|_| {
                EngineError::new(ErrorKind::Timeout, "yt-dlp demorou demais para responder")
            })?
            .map_err(|error| {
                EngineError::new(
                    ErrorKind::Unsupported,
                    format!(
                        "não foi possível executar {}: {error}",
                        tools.yt_dlp.display()
                    ),
                )
            })?;
        if !output.status.success() {
            let mut tail = StderrTail::default();
            for line in String::from_utf8_lossy(&output.stderr).lines() {
                tail.push(line);
            }
            return Err(tail.into_error(output.status.code()));
        }
        MediaInfo::parse(&String::from_utf8_lossy(&output.stdout))
    }
}

#[async_trait]
impl DownloadEngine for MediaEngine {
    fn capabilities(&self) -> EngineCapabilities {
        EngineCapabilities {
            ranges: false,
            resume: true,
            hash: false,
            p2p: false,
        }
    }

    async fn probe(&self, url: &Url) -> Result<Probe, EngineError> {
        let info = self.describe(url).await?;
        Ok(Probe {
            final_url: url.clone(),
            filename: Some(info.filename()),
            total_bytes: info.total_bytes,
            supports_ranges: false,
            etag: None,
            last_modified: None,
            content_type: None,
            protocol: Protocol::Media,
        })
    }

    async fn start(
        &self,
        task: DownloadTask,
        listener: ProgressListener,
    ) -> Result<DownloadHandle, EngineError> {
        let tools = self.tools()?;
        let folder = task.spec.destination_dir.join(&task.spec.filename);
        let limit = self.limiter.as_ref().and_then(|limiter| limiter.limit());
        // Built first: an impossible format (MP3 without FFmpeg) fails before touching disk.
        let capture = Capture {
            program: tools.yt_dlp.clone(),
            args: args::download(
                &tools,
                &task.spec.url,
                &folder,
                limit,
                task.spec.media_format,
            )?,
        };
        tokio::fs::create_dir_all(&folder).await.map_err(|error| {
            EngineError::new(
                ErrorKind::Storage,
                format!("não foi possível criar {}: {error}", folder.display()),
            )
        })?;
        let child = capture.spawn()?;
        let (control, receiver) = watch::channel(None);
        let join = tokio::spawn(run(child, listener, receiver));
        Ok(DownloadHandle::new(control, join))
    }
}
