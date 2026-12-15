use std::{
    fmt::Debug,
    net::{Ipv4Addr, SocketAddrV4},
    sync::Arc,
    time::Duration,
};

/// Default bootstrap nodes for the secp256k1 DHT network.
const DEFAULT_BOOTSTRAP_NODES: [&str; 2] = ["direct.njump.me:6881", "cantillon.fiatjaf.com:6881"];

/// Filters incoming DHT requests.
pub trait RequestFilter: Debug + Send + Sync {
    /// Return whether a request from `from` should be handled.
    fn allow_request(&self, from: SocketAddrV4) -> bool;
}

/// Configuration for a [`super::DhtClient`].
#[non_exhaustive]
#[derive(Clone, Debug)]
pub struct DhtConfig {
    /// UDP port used by the DHT node.
    ///
    /// When `None`, the DHT implementation's default port is used.
    pub port: Option<u16>,
    /// Whether the DHT node should answer incoming requests.
    pub server_mode: bool,
    /// Known public IPv4 address used to generate a BEP 42 secure node ID.
    ///
    /// When `None`, the DHT discovers its public address from peers.
    pub public_ip: Option<Ipv4Addr>,
    /// DHT nodes used to bootstrap discovery.
    ///
    /// When `None`, the default secp256k1 bootstrap nodes (`direct.njump.me:6881`
    /// and `cantillon.fiatjaf.com:6881`) are used.
    pub bootstrap: Option<Vec<SocketAddrV4>>,
    /// Local IPv4 address to bind the DHT socket to.
    ///
    /// This is only honored by DHT implementations that support binding to a
    /// specific address. The current implementation ignores it.
    pub bind_address: Option<Ipv4Addr>,
    /// Maximum duration for a DHT request.
    ///
    /// The current implementation uses an adaptive request timeout and ignores
    /// this value.
    pub request_timeout: Duration,
    /// Filter for incoming DHT requests.
    pub request_filter: Option<Arc<dyn RequestFilter>>,
}

impl Default for DhtConfig {
    fn default() -> Self {
        Self {
            port: None,
            server_mode: false,
            public_ip: None,
            bootstrap: None,
            bind_address: None,
            request_timeout: crate::DEFAULT_DHT_REQUEST_TIMEOUT,
            request_filter: None,
        }
    }
}

impl DhtConfig {
    pub(super) fn into_nostrline(self) -> nostrline::Config {
        let bootstrap = match self.bootstrap {
            Some(nodes) => nodes.into_iter().map(|node| node.to_string()).collect(),
            None => DEFAULT_BOOTSTRAP_NODES
                .iter()
                .map(|node| (*node).to_string())
                .collect(),
        };

        let mut config = nostrline::Config {
            bootstrap,
            port: self.port,
            server_mode: self.server_mode,
            public_ip: self.public_ip,
            ..Default::default()
        };

        if let Some(filter) = self.request_filter {
            config.server_settings = nostrline::ServerSettings {
                filter: Box::new(NostrlineRequestFilter(filter)),
                ..Default::default()
            };
        }

        config
    }
}

#[derive(Clone, Debug)]
struct NostrlineRequestFilter(Arc<dyn RequestFilter>);

impl NostrlineRequestFilter {
    fn is_allowed(&self, from: SocketAddrV4) -> bool {
        self.0.allow_request(from)
    }
}

impl nostrline::RequestFilter for NostrlineRequestFilter {
    fn allow_request(&self, _request: &nostrline::RequestSpecific, from: SocketAddrV4) -> bool {
        self.is_allowed(from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_to_secp256k1_bootstrap_nodes() {
        let nostrline = DhtConfig::default().into_nostrline();

        assert_eq!(
            nostrline.bootstrap,
            vec!["direct.njump.me:6881", "cantillon.fiatjaf.com:6881"]
        );
    }

    #[test]
    fn converts_client_configuration_to_nostrline() {
        let bootstrap = "127.0.0.1:6881".parse().unwrap();
        let config = DhtConfig {
            port: Some(6881),
            server_mode: true,
            public_ip: Some("203.0.113.10".parse().unwrap()),
            bootstrap: Some(vec![bootstrap]),
            bind_address: Some(Ipv4Addr::LOCALHOST),
            request_timeout: Duration::from_secs(5),
            ..Default::default()
        };

        let nostrline = config.into_nostrline();

        assert_eq!(nostrline.port, Some(6881));
        assert_eq!(nostrline.public_ip, Some("203.0.113.10".parse().unwrap()));
        assert_eq!(nostrline.bootstrap, vec![bootstrap.to_string()]);
        assert!(nostrline.server_mode);
    }

    #[derive(Debug)]
    struct LocalhostOnly;

    impl RequestFilter for LocalhostOnly {
        fn allow_request(&self, from: SocketAddrV4) -> bool {
            from.ip().is_loopback()
        }
    }

    #[test]
    fn nostrline_request_filter_delegates_to_dht_filter() {
        let filter = NostrlineRequestFilter(Arc::new(LocalhostOnly));

        assert!(filter.is_allowed("127.0.0.1:6881".parse().unwrap()));
        assert!(!filter.is_allowed("203.0.113.10:6881".parse().unwrap()));
    }
}
