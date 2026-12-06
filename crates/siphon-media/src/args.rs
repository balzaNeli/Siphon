//! yt-dlp command lines, kept apart from process handling so they can be tested.

use std::ffi::OsString;
use std::path::Path;

use url::Url;

use crate::progress;
use crate::tools::MediaTools;

/// Best video plus best audio merged by FFmpeg; without FFmpeg, the best single file.
pub fn format(tools: &MediaTools) -> &'static str {
    if tools.ffmpeg.is_some() {
        "bv*+ba/b"
    } else {
        "b"
    }
}

fn common(tools: &MediaTools) -> Vec<OsString> {
    let mut args: Vec<OsString> = vec![
        "--no-playlist".into(),
        "--no-warnings".into(),
        "--ignore-config".into(),
        "-f".into(),
        format(tools).into(),
    ];
    if let Some(ffmpeg) = &tools.ffmpeg {
        args.push("--ffmpeg-location".into());
        args.push(ffmpeg.into());
    }
    args
}

pub fn probe(tools: &MediaTools, url: &Url) -> Vec<OsString> {
    let mut args = common(tools);
    args.push("--dump-single-json".into());
    args.push("--".into());
    args.push(url.as_str().into());
    args
}

/// Downloads into `folder`, continuing any `.part` files a paused run left there.
pub fn download(
    tools: &MediaTools,
    url: &Url,
    folder: &Path,
    limit_bps: Option<u64>,
) -> Vec<OsString> {
    let mut args = common(tools);
    args.extend([
        "--newline".into(),
        "--continue".into(),
        "--no-mtime".into(),
        "--windows-filenames".into(),
        "--progress-template".into(),
        progress::template().into(),
        "-P".into(),
        folder.into(),
        "-o".into(),
        "%(title).150B.%(ext)s".into(),
    ]);
    if let Some(limit) = limit_bps {
        args.push("--limit-rate".into());
        args.push(limit.to_string().into());
    }
    args.push("--".into());
    args.push(url.as_str().into());
    args
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn tools(ffmpeg: bool) -> MediaTools {
        MediaTools {
            yt_dlp: PathBuf::from("yt-dlp"),
            ffmpeg: ffmpeg.then(|| PathBuf::from("/usr/bin/ffmpeg")),
        }
    }

    fn strings(args: Vec<OsString>) -> Vec<String> {
        args.into_iter()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn merges_streams_only_when_ffmpeg_is_available() {
        let url = Url::parse("https://video.example/w?v=1").unwrap();
        let with = strings(probe(&tools(true), &url));
        assert!(with.windows(2).any(|pair| pair == ["-f", "bv*+ba/b"]));
        assert!(with
            .windows(2)
            .any(|pair| pair == ["--ffmpeg-location", "/usr/bin/ffmpeg"]));
        let without = strings(probe(&tools(false), &url));
        assert!(without.windows(2).any(|pair| pair == ["-f", "b"]));
        assert!(!without.contains(&"--ffmpeg-location".to_string()));
    }

    #[test]
    fn the_url_always_comes_after_the_options() {
        // A url starting with "-" must never be read as an option.
        let url = Url::parse("https://video.example/w?v=1").unwrap();
        let args = strings(download(
            &tools(true),
            &url,
            Path::new("/tmp/out"),
            Some(1000),
        ));
        assert_eq!(
            &args[args.len() - 2..],
            ["--", "https://video.example/w?v=1"]
        );
        assert!(args.windows(2).any(|pair| pair == ["--limit-rate", "1000"]));
        assert!(args.windows(2).any(|pair| pair == ["-P", "/tmp/out"]));
    }
}
