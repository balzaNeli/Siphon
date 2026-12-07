//! Which engine a download belongs to, and how a URL is recognized as one of them.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use url::Url;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum Protocol {
    #[default]
    Http,
    Torrent,
    Media,
}

impl Protocol {
    pub const ALL: [Protocol; 3] = [Self::Http, Self::Torrent, Self::Media];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Http => "http",
            Self::Torrent => "torrent",
            Self::Media => "media",
        }
    }
}

impl fmt::Display for Protocol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Protocol {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|protocol| protocol.as_str() == value)
            .ok_or_else(|| format!("unknown protocol: {value}"))
    }
}

/// What the user asked for when adding a URL.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SourceKind {
    /// Let Siphon decide from the URL and what the server answers.
    #[default]
    Auto,
    /// Capture the video or audio of a page through the media engine.
    Media,
}

/// The file a media capture should produce. Without one, yt-dlp keeps the best
/// quality in whatever container it picks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MediaFormat {
    /// Video with audio, in an MP4 container.
    Mp4,
    /// Audio only, converted to MP3 (needs FFmpeg).
    Mp3,
}

impl MediaFormat {
    pub const ALL: [MediaFormat; 2] = [Self::Mp4, Self::Mp3];

    /// Also the file extension the capture ends with.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Mp4 => "mp4",
            Self::Mp3 => "mp3",
        }
    }
}

impl fmt::Display for MediaFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for MediaFormat {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|format| format.as_str() == value)
            .ok_or_else(|| format!("unknown media format: {value}"))
    }
}

/// The protocol a URL implies by itself, before asking any server.
pub fn detect_protocol(url: &Url) -> Protocol {
    if url.scheme() == "magnet" || is_torrent_file(url) {
        Protocol::Torrent
    } else {
        Protocol::Http
    }
}

/// `.torrent` files, local (`file://`) or remote (`http(s)://`).
pub fn is_torrent_file(url: &Url) -> bool {
    matches!(url.scheme(), "file" | "http" | "https")
        && url
            .path_segments()
            .and_then(|mut segments| segments.next_back())
            .is_some_and(|last| last.to_ascii_lowercase().ends_with(".torrent"))
}

/// Schemes Siphon accepts when adding a download.
pub fn is_supported_scheme(url: &Url) -> bool {
    match url.scheme() {
        "http" | "https" | "magnet" => true,
        "file" => is_torrent_file(url),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(text: &str) -> Url {
        Url::parse(text).unwrap()
    }

    #[test]
    fn protocol_round_trips_through_its_name() {
        for protocol in Protocol::ALL {
            assert_eq!(protocol.as_str().parse::<Protocol>(), Ok(protocol));
        }
        assert!("ftp".parse::<Protocol>().is_err());
    }

    #[test]
    fn media_formats_round_trip_through_their_names() {
        for format in MediaFormat::ALL {
            assert_eq!(format.as_str().parse::<MediaFormat>(), Ok(format));
        }
        assert_eq!(serde_json::to_string(&MediaFormat::Mp3).unwrap(), "\"mp3\"");
        assert_eq!(
            serde_json::from_str::<MediaFormat>("\"mp4\"").unwrap(),
            MediaFormat::Mp4
        );
        assert!("webm".parse::<MediaFormat>().is_err());
    }

    #[test]
    fn magnets_and_torrent_files_are_torrents() {
        assert_eq!(
            detect_protocol(&url("magnet:?xt=urn:btih:abcdef")),
            Protocol::Torrent
        );
        assert_eq!(
            detect_protocol(&url("https://example.com/linux.ISO.torrent")),
            Protocol::Torrent
        );
        assert_eq!(
            detect_protocol(&url("file:///home/me/ubuntu.torrent")),
            Protocol::Torrent
        );
        assert_eq!(
            detect_protocol(&url("https://example.com/file.zip")),
            Protocol::Http
        );
        assert_eq!(
            detect_protocol(&url("https://example.com/torrent/page")),
            Protocol::Http
        );
    }

    #[test]
    fn only_torrent_files_are_accepted_from_disk() {
        assert!(is_supported_scheme(&url("file:///tmp/a.torrent")));
        assert!(!is_supported_scheme(&url("file:///etc/passwd")));
        assert!(!is_supported_scheme(&url("ftp://example.com/a.zip")));
        assert!(is_supported_scheme(&url("magnet:?xt=urn:btih:abc")));
    }
}
