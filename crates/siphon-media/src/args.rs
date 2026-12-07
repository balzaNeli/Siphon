//! yt-dlp command lines, kept apart from process handling so they can be tested.

use std::ffi::OsString;
use std::path::Path;

use siphon_core::protocol::MediaFormat;
use siphon_core::retry::{EngineError, ErrorKind};
use url::Url;

use crate::progress;
use crate::tools::MediaTools;

/// yt-dlp's own `-t mp4` preset: H.264 + AAC, merged and remuxed into MP4.
const MP4_SORT: &str = "vcodec:h264,lang,quality,res,fps,hdr:12,acodec:aac";

/// Which streams to fetch and what to turn them into.
fn selection(
    tools: &MediaTools,
    format: Option<MediaFormat>,
) -> Result<Vec<OsString>, EngineError> {
    let ffmpeg = tools.ffmpeg.is_some();
    let args: &[&str] = match (format, ffmpeg) {
        // Best video plus best audio merged by FFmpeg; without it, the best single file.
        (None, true) => &["-f", "bv*+ba/b"],
        (None, false) => &["-f", "b"],
        (Some(MediaFormat::Mp4), true) => &[
            "-f",
            "bv*+ba/b",
            "-S",
            MP4_SORT,
            "--merge-output-format",
            "mp4",
            "--remux-video",
            "mp4",
        ],
        (Some(MediaFormat::Mp4), false) => &["-f", "b[ext=mp4]"],
        (Some(MediaFormat::Mp3), true) => &[
            "-f",
            "ba[acodec^=mp3]/ba/b",
            "-x",
            "--audio-format",
            "mp3",
            "--audio-quality",
            "0",
        ],
        (Some(MediaFormat::Mp3), false) => {
            return Err(EngineError::new(
                ErrorKind::Unsupported,
                "converter para MP3 precisa do FFmpeg: instale-o ou indique o caminho nas Configurações",
            ))
        }
    };
    Ok(args.iter().map(OsString::from).collect())
}

fn common(tools: &MediaTools, format: Option<MediaFormat>) -> Result<Vec<OsString>, EngineError> {
    let mut args: Vec<OsString> = vec![
        "--no-playlist".into(),
        "--no-warnings".into(),
        "--ignore-config".into(),
    ];
    args.extend(selection(tools, format)?);
    if let Some(ffmpeg) = &tools.ffmpeg {
        args.push("--ffmpeg-location".into());
        args.push(ffmpeg.into());
    }
    Ok(args)
}

/// The probe only needs the title and an approximate size: no format conversion.
pub fn probe(tools: &MediaTools, url: &Url) -> Vec<OsString> {
    let mut args = common(tools, None).expect("the default selection never fails");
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
    format: Option<MediaFormat>,
) -> Result<Vec<OsString>, EngineError> {
    let mut args = common(tools, format)?;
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
    Ok(args)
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

    fn download_args(ffmpeg: bool, format: Option<MediaFormat>) -> Vec<String> {
        let url = Url::parse("https://video.example/w?v=1").unwrap();
        strings(download(&tools(ffmpeg), &url, Path::new("/tmp/out"), None, format).unwrap())
    }

    fn has(args: &[String], pair: [&str; 2]) -> bool {
        args.windows(2).any(|window| window == pair)
    }

    #[test]
    fn mp4_uses_the_yt_dlp_mp4_preset_when_ffmpeg_can_merge() {
        let args = download_args(true, Some(MediaFormat::Mp4));
        assert!(has(&args, ["-f", "bv*+ba/b"]));
        assert!(has(
            &args,
            ["-S", "vcodec:h264,lang,quality,res,fps,hdr:12,acodec:aac"]
        ));
        assert!(has(&args, ["--merge-output-format", "mp4"]));
        assert!(has(&args, ["--remux-video", "mp4"]));
    }

    #[test]
    fn mp4_without_ffmpeg_takes_a_single_mp4_file() {
        let args = download_args(false, Some(MediaFormat::Mp4));
        assert!(has(&args, ["-f", "b[ext=mp4]"]));
        assert!(!args.contains(&"--merge-output-format".to_string()));
    }

    #[test]
    fn mp3_extracts_the_best_audio() {
        let args = download_args(true, Some(MediaFormat::Mp3));
        assert!(has(&args, ["-f", "ba[acodec^=mp3]/ba/b"]));
        assert!(args.contains(&"-x".to_string()));
        assert!(has(&args, ["--audio-format", "mp3"]));
        assert!(has(&args, ["--audio-quality", "0"]));
    }

    #[test]
    fn mp3_needs_ffmpeg() {
        let url = Url::parse("https://video.example/w?v=1").unwrap();
        let error = download(
            &tools(false),
            &url,
            Path::new("/tmp/out"),
            None,
            Some(MediaFormat::Mp3),
        )
        .unwrap_err();
        assert_eq!(error.kind, ErrorKind::Unsupported);
        assert!(error.message.contains("FFmpeg"), "{}", error.message);
    }

    #[test]
    fn no_format_keeps_the_best_quality_as_is() {
        assert!(has(&download_args(true, None), ["-f", "bv*+ba/b"]));
        assert!(has(&download_args(false, None), ["-f", "b"]));
    }

    #[test]
    fn the_url_always_comes_after_the_options() {
        // A url starting with "-" must never be read as an option.
        let url = Url::parse("https://video.example/w?v=1").unwrap();
        let args =
            strings(download(&tools(true), &url, Path::new("/tmp/out"), Some(1000), None).unwrap());
        assert_eq!(
            &args[args.len() - 2..],
            ["--", "https://video.example/w?v=1"]
        );
        assert!(args.windows(2).any(|pair| pair == ["--limit-rate", "1000"]));
        assert!(args.windows(2).any(|pair| pair == ["-P", "/tmp/out"]));
    }
}
