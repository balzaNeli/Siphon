use std::time::Duration;

mod common;
pub mod engine;
mod multi;
pub mod probe;
mod resume;
mod single;
mod worker;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
/// Longest silence tolerated between two reads before the connection is retried.
const READ_TIMEOUT: Duration = Duration::from_secs(30);
/// Detects peers that vanished mid-download without waiting for the read timeout.
const TCP_KEEPALIVE: Duration = Duration::from_secs(60);
/// The queue caps the whole app at 24 connections (3 downloads x 8), plus probes:
/// keeping 32 idle handshakes per host avoids paying TLS again on every retry.
const POOL_MAX_IDLE_PER_HOST: usize = 32;
/// HTTP/2 per-stream receive window: at least one full BDP for a fast, high-latency link.
const HTTP2_STREAM_WINDOW: u32 = 2 * 1024 * 1024;
/// HTTP/2 connection window: room for every stream to keep its window full.
const HTTP2_CONNECTION_WINDOW: u32 = 16 * 1024 * 1024;

/// HTTP client with the timeouts a download manager needs: without them a server that
/// stops sending keeps a download waiting forever. The transport is tuned for bulk
/// throughput (large HTTP/2 windows, pooled TLS handshakes, no Nagle delay).
pub fn default_client() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(concat!("Siphon/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(CONNECT_TIMEOUT)
        .read_timeout(READ_TIMEOUT)
        .tcp_nodelay(true)
        .tcp_keepalive(TCP_KEEPALIVE)
        .pool_max_idle_per_host(POOL_MAX_IDLE_PER_HOST)
        .http2_initial_stream_window_size(HTTP2_STREAM_WINDOW)
        .http2_initial_connection_window_size(HTTP2_CONNECTION_WINDOW)
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
}
