//! What the user typed or picked: a URL, a magnet link or a `.torrent` file on disk.

use std::path::Path;

use url::Url;

/// Turns user input into a URL. Absolute paths to `.torrent` files become `file://` URLs
/// (on Windows `C:\x.torrent` would otherwise parse as a URL with scheme `c`).
pub fn parse_source(input: &str) -> Result<Url, String> {
    let input = input.trim();
    if input.is_empty() {
        return Err("informe uma URL".into());
    }
    let path = Path::new(input);
    if path.is_absolute() && input.to_ascii_lowercase().ends_with(".torrent") {
        return Url::from_file_path(path).map_err(|()| format!("caminho inválido: {input}"));
    }
    Url::parse(input).map_err(|error| format!("URL inválida: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_urls_and_magnets() {
        assert_eq!(
            parse_source("  https://example.com/a.zip ")
                .unwrap()
                .as_str(),
            "https://example.com/a.zip"
        );
        assert_eq!(
            parse_source("magnet:?xt=urn:btih:abc").unwrap().scheme(),
            "magnet"
        );
    }

    #[cfg(unix)]
    #[test]
    fn turns_torrent_paths_into_file_urls() {
        let url = parse_source("/home/me/My Linux.torrent").unwrap();
        assert_eq!(url.as_str(), "file:///home/me/My%20Linux.torrent");
    }

    #[cfg(windows)]
    #[test]
    fn turns_windows_torrent_paths_into_file_urls() {
        let url = parse_source(r"C:\Users\me\linux.torrent").unwrap();
        assert_eq!(url.as_str(), "file:///C:/Users/me/linux.torrent");
    }

    #[test]
    fn rejects_empty_and_garbage_input() {
        assert!(parse_source("   ").is_err());
        assert!(parse_source("not a url").is_err());
    }
}
