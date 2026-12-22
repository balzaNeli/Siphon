//! Reproducible throughput benchmark for the HTTP download engine.
//!
//! Serves one deterministic 256 MiB payload from a local axum server (the same
//! shape as the Task 9 test server: `HEAD`, `Accept-Ranges: bytes` and
//! `Range: bytes=start-end`) and downloads it with 1, 8 and 16 connections.
//! Every run is written to a temporary file, checked against the original size
//! and SHA-256, and removed afterwards.
//!
//! Run it optimized:
//!
//! ```powershell
//! cargo run --release -p siphon-core --example bench_throughput
//! ```

use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::body::Body;
use axum::extract::State;
use axum::http::{header, HeaderMap, Method, Response, StatusCode};
use axum::routing::any;
use axum::Router;
use bytes::Bytes;
use sha2::{Digest, Sha256};
use tokio::net::TcpListener;
use url::Url;
use uuid::Uuid;

use siphon_core::engine::DownloadEngine;
use siphon_core::hash::{hash_file, HashAlgorithm};
use siphon_core::http::engine::HttpDownloadEngine;
use siphon_core::protocol::Protocol;
use siphon_core::state::DownloadState;
use siphon_core::types::{DownloadSpec, DownloadTask};

/// Large enough to amortize setup, small enough to keep the whole run quick.
const PAYLOAD_BYTES: usize = 256 * 1024 * 1024;
/// Same default the app wires into the engine.
const MIN_CHUNK: u64 = 512 * 1024;
const SCENARIOS: [u16; 3] = [1, 8, 16];
const ROUTE: &str = "/payload.bin";

struct ScenarioResult {
    connections: u16,
    elapsed: Duration,
    steals: u32,
    retries: u32,
}

#[tokio::main]
async fn main() {
    let payload = deterministic_payload();
    let expected_hash = sha256_hex(&payload);
    let base = spawn_server(payload.clone()).await;

    println!("Siphon HTTP throughput benchmark");
    println!(
        "  payload:  {} MiB ({} bytes)",
        PAYLOAD_BYTES / (1024 * 1024),
        PAYLOAD_BYTES
    );
    println!("  server:   {base}");
    println!("  min chunk: {} KiB", MIN_CHUNK / 1024);
    println!("  sha256:   {expected_hash}");
    println!();
    println!(
        "{:<12} {:>12} {:>12} {:>8} {:>8} {:>10}",
        "connections", "time (ms)", "MB/s", "steals", "retries", "integrity"
    );

    for connections in SCENARIOS {
        let result = run_scenario(&base, &expected_hash, connections).await;
        let seconds = result.elapsed.as_secs_f64();
        let throughput = PAYLOAD_BYTES as f64 / seconds / (1024.0 * 1024.0);
        println!(
            "{:<12} {:>12.1} {:>12.1} {:>8} {:>8} {:>10}",
            result.connections,
            result.elapsed.as_secs_f64() * 1000.0,
            throughput,
            result.steals,
            result.retries,
            "ok"
        );
    }
    println!();
    println!("MB/s = MiB/s (1024² bytes); integrity = size + SHA-256 match.");
}

/// One 256 MiB allocation: the server hands out zero-copy `Bytes` slices of it.
fn deterministic_payload() -> Bytes {
    let mut data = vec![0u8; PAYLOAD_BYTES];
    let pattern: Vec<u8> = (0..1024 * 1024).map(|i| (i % 251) as u8).collect();
    for chunk in data.chunks_mut(pattern.len()) {
        chunk.copy_from_slice(&pattern[..chunk.len()]);
    }
    Bytes::from(data)
}

fn sha256_hex(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

async fn spawn_server(payload: Bytes) -> Url {
    let app = Router::new().route(ROUTE, any(serve)).with_state(payload);
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind benchmark server");
    let addr = listener.local_addr().expect("benchmark server address");
    tokio::spawn(async move {
        axum::serve(listener, app).await.expect("benchmark server");
    });
    Url::parse(&format!("http://{addr}")).expect("benchmark url")
}

async fn serve(State(payload): State<Bytes>, method: Method, headers: HeaderMap) -> Response<Body> {
    let total = payload.len() as u64;
    if method == Method::HEAD {
        return Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_LENGTH, total.to_string())
            .header(header::ACCEPT_RANGES, "bytes")
            .header(header::ETAG, "\"bench\"")
            .body(Body::empty())
            .expect("head response");
    }

    match parse_range(&headers, total) {
        Some((start, end)) => {
            let body = payload.slice(start as usize..=end as usize);
            Response::builder()
                .status(StatusCode::PARTIAL_CONTENT)
                .header(
                    header::CONTENT_RANGE,
                    format!("bytes {start}-{end}/{total}"),
                )
                .header(header::ACCEPT_RANGES, "bytes")
                .header(header::CONTENT_LENGTH, body.len().to_string())
                .body(Body::from(body))
                .expect("range response")
        }
        None => Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_LENGTH, total.to_string())
            .header(header::ACCEPT_RANGES, "bytes")
            .body(Body::from(payload))
            .expect("full response"),
    }
}

fn parse_range(headers: &HeaderMap, total: u64) -> Option<(u64, u64)> {
    let spec = headers
        .get(header::RANGE)?
        .to_str()
        .ok()?
        .strip_prefix("bytes=")?;
    let (start, end) = spec.split_once('-')?;
    let start: u64 = start.parse().ok()?;
    let end = if end.is_empty() {
        total.saturating_sub(1)
    } else {
        end.parse().ok()?
    };
    (start <= end && end < total).then_some((start, end))
}

async fn run_scenario(base: &Url, expected_hash: &str, connections: u16) -> ScenarioResult {
    let destination_dir = std::env::temp_dir();
    let filename = format!("siphon-bench-{}-{connections}.bin", Uuid::new_v4());
    let path = destination_dir.join(&filename);
    let _ = std::fs::remove_file(&path);

    let spec = DownloadSpec {
        id: Uuid::new_v4(),
        url: base.join(ROUTE).expect("benchmark url"),
        destination_dir,
        filename,
        connections,
        protocol: Protocol::Http,
        media_format: None,
    };
    let engine = HttpDownloadEngine::with_config(connections, MIN_CHUNK);

    let started = Instant::now();
    let handle = engine
        .start(DownloadTask { spec, resume: None }, Arc::new(|_| {}))
        .await
        .expect("benchmark download starts");
    let outcome = handle.wait().await.expect("benchmark download completes");
    let elapsed = started.elapsed();

    assert_eq!(outcome.state, DownloadState::Completed);
    let size = std::fs::metadata(&path)
        .expect("downloaded benchmark file")
        .len();
    assert_eq!(
        size, PAYLOAD_BYTES as u64,
        "size mismatch with {connections}"
    );
    let hash = hash_file(&path, HashAlgorithm::Sha256).expect("hash benchmark file");
    assert_eq!(hash, expected_hash, "sha256 mismatch with {connections}");
    std::fs::remove_file(&path).expect("remove benchmark file");

    ScenarioResult {
        connections,
        elapsed,
        steals: outcome.stats.steals,
        retries: outcome.stats.retries,
    }
}
