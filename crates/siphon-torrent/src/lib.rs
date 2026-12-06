//! BitTorrent engine for Siphon: magnets and `.torrent` files behind the same
//! `DownloadEngine` contract as HTTP, powered by librqbit.

mod config;
mod engine;
mod source;
mod transfer;

pub use config::TorrentConfig;
pub use engine::TorrentEngine;
pub use source::{TorrentInfo, TorrentSource};
