//! Downloads between two local librqbit sessions: a seeder serving a folder and the
//! engine under test, connected directly (no DHT, trackers or discovery).

use std::net::SocketAddr;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use librqbit::limits::LimitsConfig;
use librqbit::{CreateTorrentOptions, ListenerOptions, Session, SessionOptions};
use siphon_core::engine::{DownloadEngine, EngineEvent, ProgressListener};
use siphon_core::protocol::Protocol;
use siphon_core::retry::ErrorKind;
use siphon_core::state::DownloadState;
use siphon_core::types::{DownloadSpec, DownloadTask};
use siphon_torrent::{TorrentConfig, TorrentEngine};
use url::Url;
use uuid::Uuid;

const BIG: usize = 3 * 1024 * 1024;

struct Seeder {
    _session: Arc<Session>,
    addr: SocketAddr,
    torrent_file: PathBuf,
    info_hash: String,
    _dir: tempfile::TempDir,
}

/// librqbit always opens an IPv6 UDP socket; some sandboxes boot without IPv6.
fn ipv6_unavailable() -> bool {
    let unavailable = std::net::UdpSocket::bind("[::]:0").is_err();
    if unavailable {
        eprintln!("skipping: this system cannot open IPv6 sockets, which librqbit requires");
    }
    unavailable
}

/// Serves a two-file folder; `upload_bps` slows it down so a test can pause midway.
async fn seeder(upload_bps: Option<u32>) -> Seeder {
    let dir = tempfile::tempdir().unwrap();
    let pack = dir.path().join("pack");
    std::fs::create_dir_all(pack.join("sub")).unwrap();
    let big: Vec<u8> = (0..BIG).map(|i| (i % 251) as u8).collect();
    std::fs::write(pack.join("big.bin"), &big).unwrap();
    std::fs::write(pack.join("sub/note.txt"), b"hello swarm").unwrap();

    let session = Session::new_with_opts(
        dir.path().to_path_buf(),
        SessionOptions {
            dht: None,
            disable_trackers: true,
            disable_local_service_discovery: true,
            listen: Some(ListenerOptions {
                listen_addr: "127.0.0.1:0".parse().unwrap(),
                ..Default::default()
            }),
            ratelimits: LimitsConfig {
                upload_bps: upload_bps.and_then(NonZeroU32::new),
                download_bps: None,
            },
            ..Default::default()
        },
    )
    .await
    .unwrap();
    let (created, _handle) = session
        .create_and_serve_torrent(
            &pack,
            CreateTorrentOptions {
                name: None,
                trackers: Vec::new(),
                piece_length: Some(256 * 1024),
            },
        )
        .await
        .unwrap();
    let torrent_file = dir.path().join("pack.torrent");
    std::fs::write(&torrent_file, created.as_bytes().unwrap()).unwrap();
    Seeder {
        addr: session.listen_addr().unwrap(),
        _session: session,
        torrent_file,
        info_hash: created.info_hash().as_string(),
        _dir: dir,
    }
}

fn engine(seeder: &Seeder) -> TorrentEngine {
    TorrentEngine::new(
        TorrentConfig::isolated(vec![seeder.addr]),
        reqwest::Client::new(),
    )
}

fn task(url: Url, dir: &Path) -> DownloadTask {
    DownloadTask {
        spec: DownloadSpec {
            id: Uuid::new_v4(),
            url,
            destination_dir: dir.to_path_buf(),
            filename: "pack.part".into(),
            connections: 0,
            protocol: Protocol::Torrent,
            media_format: None,
        },
        resume: None,
    }
}

fn recorder() -> (ProgressListener, Arc<Mutex<Vec<EngineEvent>>>) {
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = events.clone();
    (
        Arc::new(move |event| sink.lock().unwrap().push(event)),
        events,
    )
}

fn file_url(path: &Path) -> Url {
    Url::from_file_path(path).unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn probes_a_torrent_file_and_a_magnet() {
    if ipv6_unavailable() {
        return;
    }
    let seeder = seeder(None).await;
    let engine = engine(&seeder);

    let probe = engine.probe(&file_url(&seeder.torrent_file)).await.unwrap();
    assert_eq!(probe.filename.as_deref(), Some("pack"));
    assert_eq!(probe.total_bytes, Some(BIG as u64 + 11));
    assert_eq!(probe.protocol, Protocol::Torrent);

    let magnet = Url::parse(&format!("magnet:?xt=urn:btih:{}&dn=pack", seeder.info_hash)).unwrap();
    let probe = engine.probe(&magnet).await.unwrap();
    assert_eq!(probe.filename.as_deref(), Some("pack"));
    assert_eq!(probe.total_bytes, None);
}

#[tokio::test(flavor = "multi_thread")]
async fn downloads_a_multi_file_torrent_into_its_working_folder() {
    if ipv6_unavailable() {
        return;
    }
    let seeder = seeder(None).await;
    let out = tempfile::tempdir().unwrap();
    let (listener, events) = recorder();

    let outcome = tokio::time::timeout(
        Duration::from_secs(60),
        engine(&seeder)
            .start(task(file_url(&seeder.torrent_file), out.path()), listener)
            .await
            .unwrap()
            .wait(),
    )
    .await
    .expect("download timed out")
    .unwrap();

    assert_eq!(outcome.state, DownloadState::Completed);
    assert_eq!(outcome.downloaded_bytes, BIG as u64 + 11);
    let folder = out.path().join("pack.part");
    assert_eq!(
        std::fs::read(folder.join("sub/note.txt")).unwrap(),
        b"hello swarm"
    );
    assert_eq!(
        std::fs::metadata(folder.join("big.bin")).unwrap().len(),
        BIG as u64
    );
    let events = events.lock().unwrap();
    assert!(events.contains(&EngineEvent::Metadata {
        total_bytes: Some(BIG as u64 + 11)
    }));
    assert!(events.contains(&EngineEvent::State(DownloadState::Downloading)));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_magnet_gets_its_metadata_from_a_peer() {
    if ipv6_unavailable() {
        return;
    }
    let seeder = seeder(None).await;
    let out = tempfile::tempdir().unwrap();
    let magnet = Url::parse(&format!("magnet:?xt=urn:btih:{}", seeder.info_hash)).unwrap();
    let (listener, events) = recorder();

    let outcome = tokio::time::timeout(
        Duration::from_secs(60),
        engine(&seeder)
            .start(task(magnet, out.path()), listener)
            .await
            .unwrap()
            .wait(),
    )
    .await
    .expect("magnet timed out")
    .unwrap();

    assert_eq!(outcome.state, DownloadState::Completed);
    assert!(out.path().join("pack.part/big.bin").exists());
    assert!(events.lock().unwrap().iter().any(|event| matches!(
        event,
        EngineEvent::Metadata { total_bytes: Some(total) } if *total == BIG as u64 + 11
    )));
}

#[tokio::test(flavor = "multi_thread")]
async fn pauses_midway_and_resumes_from_the_files_on_disk() {
    if ipv6_unavailable() {
        return;
    }
    let seeder = seeder(Some(512 * 1024)).await;
    let out = tempfile::tempdir().unwrap();
    let engine = engine(&seeder);
    let url = file_url(&seeder.torrent_file);
    let (listener, events) = recorder();

    let handle = engine
        .start(task(url.clone(), out.path()), listener)
        .await
        .unwrap();
    tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            let progressed = events.lock().unwrap().iter().any(|event| {
                matches!(event, EngineEvent::Progress { downloaded_bytes, .. } if *downloaded_bytes > 0)
            });
            if progressed {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("no progress before pausing");
    handle.pause();
    let paused = handle.wait().await.unwrap();
    assert_eq!(paused.state, DownloadState::Paused);
    assert!(
        paused.downloaded_bytes < BIG as u64,
        "paused after it finished"
    );

    let (listener, _) = recorder();
    let resumed = tokio::time::timeout(
        Duration::from_secs(60),
        engine
            .start(task(url, out.path()), listener)
            .await
            .unwrap()
            .wait(),
    )
    .await
    .expect("resume timed out")
    .unwrap();
    assert_eq!(resumed.state, DownloadState::Completed);
    let big = std::fs::read(out.path().join("pack.part/big.bin")).unwrap();
    assert!(big
        .iter()
        .enumerate()
        .all(|(i, byte)| *byte == (i % 251) as u8));
}

#[tokio::test(flavor = "multi_thread")]
async fn cancelling_a_magnet_that_never_resolves_stops_right_away() {
    if ipv6_unavailable() {
        return;
    }
    // A peer that accepts connections but never answers: the metadata lookup hangs.
    let silent = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let engine = TorrentEngine::new(
        TorrentConfig::isolated(vec![silent.local_addr().unwrap()]),
        reqwest::Client::new(),
    );
    let out = tempfile::tempdir().unwrap();
    let magnet =
        Url::parse("magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567").unwrap();
    let (listener, _) = recorder();

    let handle = engine
        .start(task(magnet, out.path()), listener)
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    handle.cancel();
    let outcome = tokio::time::timeout(Duration::from_secs(5), handle.wait())
        .await
        .expect("cancel hung")
        .unwrap();
    assert_eq!(outcome.state, DownloadState::Cancelled);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_missing_torrent_file_is_reported() {
    let engine = TorrentEngine::new(TorrentConfig::isolated(Vec::new()), reqwest::Client::new());
    let missing = std::env::temp_dir().join(format!("{}.torrent", Uuid::new_v4()));
    let error = engine.probe(&file_url(&missing)).await.unwrap_err();
    assert_eq!(error.kind, ErrorKind::NotFound);
}
