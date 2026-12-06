//! Media capture engine for Siphon: video and audio from pages supported by yt-dlp,
//! merged with FFmpeg, behind the same `DownloadEngine` contract as HTTP.
//!
//! yt-dlp and FFmpeg are external programs: their paths come from the settings or the
//! system PATH, and the engine reports clearly when they are missing.

mod args;
mod capture;
mod engine;
mod failure;
mod info;
mod progress;
mod tools;

pub use engine::MediaEngine;
pub use info::MediaInfo;
pub use tools::{MediaTools, ToolInfo, ToolPaths, ToolStatus};
