//! What yt-dlp says about a page before downloading (`--dump-single-json`).

use serde::Deserialize;
use siphon_core::filename::sanitize_filename;
use siphon_core::retry::{EngineError, ErrorKind};

#[derive(Debug, Deserialize)]
struct RawInfo {
    #[serde(rename = "_type")]
    kind: Option<String>,
    title: Option<String>,
    ext: Option<String>,
    filesize: Option<u64>,
    filesize_approx: Option<u64>,
    #[serde(default)]
    requested_formats: Vec<RawFormat>,
    is_live: Option<bool>,
}

#[derive(Debug, Deserialize)]
struct RawFormat {
    filesize: Option<u64>,
    filesize_approx: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaInfo {
    pub title: String,
    pub ext: String,
    /// Exact or estimated size of everything that will be downloaded.
    pub total_bytes: Option<u64>,
    pub is_live: bool,
}

impl MediaInfo {
    pub fn parse(json: &str) -> Result<Self, EngineError> {
        let raw: RawInfo = serde_json::from_str(json).map_err(|error| {
            EngineError::new(
                ErrorKind::Unsupported,
                format!("resposta inesperada do yt-dlp: {error}"),
            )
        })?;
        if raw.kind.as_deref() == Some("playlist") {
            return Err(EngineError::new(
                ErrorKind::Unsupported,
                "playlists ainda não são suportadas: adicione cada vídeo separadamente",
            ));
        }
        let total_bytes = if raw.requested_formats.is_empty() {
            raw.filesize.or(raw.filesize_approx)
        } else {
            // Video and audio downloaded separately, then merged.
            raw.requested_formats
                .iter()
                .try_fold(0u64, |total, format| {
                    total.checked_add(format.filesize.or(format.filesize_approx)?)
                })
        };
        Ok(Self {
            title: raw.title.unwrap_or_else(|| "video".to_string()),
            ext: raw.ext.unwrap_or_else(|| "mp4".to_string()),
            total_bytes,
            is_live: raw.is_live.unwrap_or(false),
        })
    }

    /// A safe file name: titles often contain slashes, which are not folders here.
    pub fn filename(&self) -> String {
        let title = self.title.replace(['/', '\\'], "-");
        sanitize_filename(&format!("{}.{}", title.trim(), self.ext))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_the_streams_that_will_be_merged() {
        let info = MediaInfo::parse(
            r#"{"_type":"video","title":"Clip","ext":"mkv",
                "requested_formats":[{"filesize":600},{"filesize_approx":400}]}"#,
        )
        .unwrap();
        assert_eq!(info.total_bytes, Some(1000));
        assert_eq!(info.filename(), "Clip.mkv");
    }

    #[test]
    fn single_files_use_their_own_size_and_unknown_sizes_stay_unknown() {
        let single = MediaInfo::parse(r#"{"title":"a","ext":"mp4","filesize_approx":42}"#).unwrap();
        assert_eq!(single.total_bytes, Some(42));
        let unknown = MediaInfo::parse(
            r#"{"title":"a","ext":"mp4","requested_formats":[{"filesize":1},{}]}"#,
        )
        .unwrap();
        assert_eq!(unknown.total_bytes, None);
    }

    #[test]
    fn unrepresentable_stream_size_stays_unknown() {
        let info = MediaInfo::parse(
            r#"{"requested_formats":[{"filesize":18446744073709551615},{"filesize":1}]}"#,
        )
        .unwrap();
        assert_eq!(info.total_bytes, None);
    }

    #[test]
    fn titles_never_become_paths() {
        let info = MediaInfo::parse(r#"{"title":"AC/DC: Live \\ 1991","ext":"webm"}"#).unwrap();
        assert_eq!(info.filename(), "AC-DC Live - 1991.webm");
    }

    #[test]
    fn rejects_playlists_and_garbage() {
        let playlist = MediaInfo::parse(r#"{"_type":"playlist","title":"mix"}"#).unwrap_err();
        assert_eq!(playlist.kind, ErrorKind::Unsupported);
        assert!(MediaInfo::parse("not json").is_err());
    }

    #[test]
    fn notices_live_streams() {
        let info = MediaInfo::parse(r#"{"title":"live","ext":"mp4","is_live":true}"#).unwrap();
        assert!(info.is_live);
    }
}
