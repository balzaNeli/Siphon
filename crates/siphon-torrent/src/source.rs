//! What a torrent URL points to, and what its metadata says before downloading.

use std::path::PathBuf;
use std::time::Duration;

use bytes::Bytes;
use librqbit::{torrent_from_bytes, Magnet};
use siphon_core::filename::sanitize_filename;
use siphon_core::protocol::is_torrent_file;
use siphon_core::retry::{classify_status, EngineError, ErrorKind};
use url::Url;

/// Remote `.torrent` files bigger than this are refused (real ones are kilobytes).
const MAX_TORRENT_FILE_BYTES: u64 = 16 * 1024 * 1024;
const FETCH_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TorrentSource {
    Magnet(String),
    File(PathBuf),
    Remote(Url),
}

impl TorrentSource {
    pub fn from_url(url: &Url) -> Result<Self, EngineError> {
        if url.scheme() == "magnet" {
            Magnet::parse(url.as_str())
                .map_err(|error| invalid(format!("link magnet inválido: {error:#}")))?;
            return Ok(Self::Magnet(url.to_string()));
        }
        if !is_torrent_file(url) {
            return Err(invalid(format!("não é um torrent: {url}")));
        }
        match url.scheme() {
            "file" => url
                .to_file_path()
                .map(Self::File)
                .map_err(|()| invalid(format!("caminho inválido: {url}"))),
            _ => Ok(Self::Remote(url.clone())),
        }
    }
}

/// Name and size of a torrent, as far as they are known before it starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TorrentInfo {
    pub name: String,
    pub total_bytes: Option<u64>,
}

/// A torrent ready to hand to the session: a magnet, or the bytes of a `.torrent`.
pub enum Loaded {
    Magnet(String),
    Metainfo(Bytes),
}

pub async fn load(client: &reqwest::Client, source: &TorrentSource) -> Result<Loaded, EngineError> {
    match source {
        TorrentSource::Magnet(magnet) => Ok(Loaded::Magnet(magnet.clone())),
        TorrentSource::File(path) => tokio::fs::read(path)
            .await
            .map(|bytes| Loaded::Metainfo(bytes.into()))
            .map_err(|error| {
                EngineError::new(
                    ErrorKind::NotFound,
                    format!("não foi possível ler {}: {error}", path.display()),
                )
            }),
        TorrentSource::Remote(url) => fetch(client, url).await.map(Loaded::Metainfo),
    }
}

pub fn describe(loaded: &Loaded) -> Result<TorrentInfo, EngineError> {
    match loaded {
        Loaded::Magnet(magnet) => describe_magnet(magnet),
        Loaded::Metainfo(bytes) => describe_metainfo(bytes),
    }
}

fn describe_magnet(magnet: &str) -> Result<TorrentInfo, EngineError> {
    let parsed = Magnet::parse(magnet)
        .map_err(|error| invalid(format!("link magnet inválido: {error:#}")))?;
    let name = match (&parsed.name, parsed.as_id20()) {
        (Some(name), _) if !name.trim().is_empty() => sanitize_filename(name),
        (_, Some(hash)) => format!("torrent-{}", &hash.as_string()[..8]),
        _ => "torrent".to_string(),
    };
    Ok(TorrentInfo {
        name,
        total_bytes: None,
    })
}

fn describe_metainfo(bytes: &[u8]) -> Result<TorrentInfo, EngineError> {
    let torrent = torrent_from_bytes(bytes)
        .map_err(|error| invalid(format!("arquivo .torrent inválido: {error}")))?;
    let info = torrent
        .info
        .data
        .validate()
        .map_err(|error| invalid(format!("arquivo .torrent inválido: {error:#}")))?;
    let name = info
        .name()
        .map(|name| sanitize_filename(&name))
        .unwrap_or_else(|| format!("torrent-{}", &torrent.info_hash.as_string()[..8]));
    Ok(TorrentInfo {
        name,
        total_bytes: Some(info.lengths().total_length()),
    })
}

async fn fetch(client: &reqwest::Client, url: &Url) -> Result<Bytes, EngineError> {
    let response = client
        .get(url.clone())
        .timeout(FETCH_TIMEOUT)
        .send()
        .await
        .map_err(|error| EngineError::new(ErrorKind::Network, error.to_string()))?;
    let status = response.status();
    if !status.is_success() {
        return Err(EngineError::new(
            classify_status(status.as_u16()),
            format!("o servidor respondeu {status} ao baixar o .torrent"),
        ));
    }
    if response
        .content_length()
        .is_some_and(|length| length > MAX_TORRENT_FILE_BYTES)
    {
        return Err(invalid("arquivo .torrent grande demais"));
    }
    let mut response = response;
    let mut buf = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| EngineError::new(ErrorKind::Network, error.to_string()))?
    {
        if (buf.len() as u64).saturating_add(chunk.len() as u64) > MAX_TORRENT_FILE_BYTES {
            return Err(invalid("arquivo .torrent grande demais"));
        }
        buf.extend_from_slice(&chunk);
    }
    Ok(Bytes::from(buf))
}

fn invalid(message: impl Into<String>) -> EngineError {
    EngineError::new(ErrorKind::InvalidUrl, message)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HASH: &str = "0123456789abcdef0123456789abcdef01234567";

    #[test]
    fn magnets_are_named_after_their_display_name_or_hash() {
        let named = describe_magnet(&format!("magnet:?xt=urn:btih:{HASH}&dn=Big%20Pack")).unwrap();
        assert_eq!(named.name, "Big Pack");
        assert_eq!(named.total_bytes, None);

        let unnamed = describe_magnet(&format!("magnet:?xt=urn:btih:{HASH}")).unwrap();
        assert_eq!(unnamed.name, "torrent-01234567");
    }

    #[test]
    fn display_names_cannot_escape_the_download_folder() {
        let info =
            describe_magnet(&format!("magnet:?xt=urn:btih:{HASH}&dn=..%2F..%2Fetc")).unwrap();
        assert_eq!(info.name, "etc");
    }

    #[test]
    fn classifies_sources() {
        let magnet = Url::parse(&format!("magnet:?xt=urn:btih:{HASH}")).unwrap();
        assert!(matches!(
            TorrentSource::from_url(&magnet),
            Ok(TorrentSource::Magnet(_))
        ));
        let remote = Url::parse("https://example.com/a.torrent").unwrap();
        assert_eq!(
            TorrentSource::from_url(&remote),
            Ok(TorrentSource::Remote(remote.clone()))
        );
        let page = Url::parse("https://example.com/a.html").unwrap();
        assert_eq!(
            TorrentSource::from_url(&page).unwrap_err().kind,
            ErrorKind::InvalidUrl
        );
        let broken = Url::parse("magnet:?dn=nothing").unwrap();
        assert_eq!(
            TorrentSource::from_url(&broken).unwrap_err().kind,
            ErrorKind::InvalidUrl
        );
    }

    #[test]
    fn rejects_garbage_metainfo() {
        let error = describe_metainfo(b"not bencode").unwrap_err();
        assert_eq!(error.kind, ErrorKind::InvalidUrl);
    }
}
