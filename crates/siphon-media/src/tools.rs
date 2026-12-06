//! Locating yt-dlp and FFmpeg: a configured path, or the system PATH.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Serialize;
use siphon_core::retry::{EngineError, ErrorKind};
use tokio::process::Command;

const VERSION_TIMEOUT: Duration = Duration::from_secs(10);

/// Paths chosen in the settings; `None` searches the PATH.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ToolPaths {
    pub yt_dlp: Option<PathBuf>,
    pub ffmpeg: Option<PathBuf>,
}

/// The executables a capture runs with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaTools {
    pub yt_dlp: PathBuf,
    /// Without FFmpeg only single-file formats can be downloaded (no merging).
    pub ffmpeg: Option<PathBuf>,
}

impl ToolPaths {
    pub fn resolve(&self) -> Result<MediaTools, EngineError> {
        let yt_dlp = locate(self.yt_dlp.as_deref(), "yt-dlp").ok_or_else(|| {
            EngineError::new(
                ErrorKind::Unsupported,
                match &self.yt_dlp {
                    Some(path) => format!("yt-dlp não encontrado em {}", path.display()),
                    None => {
                        "yt-dlp não encontrado: instale-o ou indique o caminho nas configurações"
                            .to_string()
                    }
                },
            )
        })?;
        Ok(MediaTools {
            yt_dlp,
            ffmpeg: locate(self.ffmpeg.as_deref(), "ffmpeg"),
        })
    }
}

fn locate(configured: Option<&Path>, name: &str) -> Option<PathBuf> {
    match configured {
        Some(path) => path.is_file().then(|| path.to_path_buf()),
        None => which::which(name).ok(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolInfo {
    pub path: String,
    pub version: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolStatus {
    pub yt_dlp: Option<ToolInfo>,
    pub ffmpeg: Option<ToolInfo>,
}

impl ToolPaths {
    /// Which tools are found and their versions, for the settings screen.
    pub async fn status(&self) -> ToolStatus {
        let yt_dlp = match locate(self.yt_dlp.as_deref(), "yt-dlp") {
            Some(path) => Some(info(path, "--version").await),
            None => None,
        };
        let ffmpeg = match locate(self.ffmpeg.as_deref(), "ffmpeg") {
            Some(path) => Some(info(path, "-version").await),
            None => None,
        };
        ToolStatus { yt_dlp, ffmpeg }
    }
}

async fn info(path: PathBuf, flag: &str) -> ToolInfo {
    let mut command = Command::new(&path);
    command.arg(flag).kill_on_drop(true);
    hide_console(&mut command);
    let version = match tokio::time::timeout(VERSION_TIMEOUT, command.output()).await {
        Ok(Ok(output)) if output.status.success() => String::from_utf8_lossy(&output.stdout)
            .lines()
            .next()
            .map(|line| line.trim().to_string()),
        _ => None,
    };
    ToolInfo {
        path: path.to_string_lossy().into_owned(),
        version,
    }
}

/// Keeps Windows from flashing a console window for every yt-dlp run.
pub(crate) fn hide_console(command: &mut Command) {
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    let _ = command;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_configured_path_must_exist() {
        let paths = ToolPaths {
            yt_dlp: Some(PathBuf::from("/definitely/not/here/yt-dlp")),
            ffmpeg: None,
        };
        let error = paths.resolve().unwrap_err();
        assert_eq!(error.kind, ErrorKind::Unsupported);
        assert!(error.message.contains("/definitely/not/here/yt-dlp"));
    }

    #[test]
    fn uses_a_configured_file() {
        let file = tempfile::NamedTempFile::new().unwrap();
        let paths = ToolPaths {
            yt_dlp: Some(file.path().to_path_buf()),
            ffmpeg: Some(PathBuf::from("/definitely/not/here/ffmpeg")),
        };
        let tools = paths.resolve().unwrap();
        assert_eq!(tools.yt_dlp, file.path());
        assert_eq!(tools.ffmpeg, None, "a missing FFmpeg only limits formats");
    }
}
