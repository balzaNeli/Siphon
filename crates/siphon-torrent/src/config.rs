use std::net::{Ipv6Addr, SocketAddr};
use std::path::PathBuf;
use std::time::Duration;

use librqbit::dht::DhtPersistenceConfig;
use librqbit::{DhtSessionConfig, ListenerOptions, SessionOptions};

/// How the BitTorrent session reaches peers.
#[derive(Debug, Clone)]
pub struct TorrentConfig {
    /// Find peers through the DHT (needed by most magnets).
    pub dht: bool,
    pub trackers: bool,
    /// Find peers on the local network.
    pub local_discovery: bool,
    /// Accept incoming peer connections on this address; `None` only connects out.
    pub listen: Option<SocketAddr>,
    /// Ask the router to forward the listening port (UPnP).
    pub port_forwarding: bool,
    /// Where the DHT routing table is kept between runs; `None` keeps nothing.
    pub state_dir: Option<PathBuf>,
    /// Peers every torrent starts with, besides the ones it discovers.
    pub extra_peers: Vec<SocketAddr>,
    /// How often progress is read from the session.
    pub poll_interval: Duration,
}

impl TorrentConfig {
    /// Public swarm: DHT, trackers, local discovery and incoming connections.
    pub fn desktop(state_dir: PathBuf) -> Self {
        Self {
            dht: true,
            trackers: true,
            local_discovery: true,
            listen: Some(SocketAddr::from((Ipv6Addr::UNSPECIFIED, 0))),
            port_forwarding: false,
            state_dir: Some(state_dir),
            extra_peers: Vec::new(),
            poll_interval: Duration::from_millis(500),
        }
    }

    /// Talks only to `peers`: no DHT, trackers, discovery or listening.
    pub fn isolated(peers: Vec<SocketAddr>) -> Self {
        Self {
            dht: false,
            trackers: false,
            local_discovery: false,
            listen: None,
            port_forwarding: false,
            state_dir: None,
            extra_peers: peers,
            poll_interval: Duration::from_millis(100),
        }
    }

    pub(crate) fn session_options(&self) -> SessionOptions {
        let dht = self.dht.then(|| DhtSessionConfig {
            persistence: self.state_dir.as_ref().map(|dir| DhtPersistenceConfig {
                config_filename: Some(dir.join("dht.json")),
                ..Default::default()
            }),
            ..Default::default()
        });
        SessionOptions {
            dht,
            disable_trackers: !self.trackers,
            disable_local_service_discovery: !self.local_discovery,
            listen: self.listen.map(|listen_addr| ListenerOptions {
                listen_addr,
                enable_upnp_port_forwarding: self.port_forwarding,
                ..Default::default()
            }),
            client_name_and_version: Some(concat!("Siphon/", env!("CARGO_PKG_VERSION")).into()),
            ..Default::default()
        }
    }
}
