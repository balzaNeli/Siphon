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

/// HTTP client with the timeouts a download manager needs: without them a server that
/// stops sending keeps a download waiting forever.
pub fn default_client() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(concat!("Siphon/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(CONNECT_TIMEOUT)
        .read_timeout(READ_TIMEOUT)
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
}
