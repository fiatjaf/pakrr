//! A server that functions as a [pakrr](https://github.com/fiatjaf/pakrr/) [gateway](https://github.com/fiatjaf/pakrr/blob/main/design/gateways.md).
//!
//! You can run this gateway as a binary or a crate for testing purposes.
//!

#![deny(missing_docs)]
#![deny(rustdoc::broken_intra_doc_links)]
#![cfg_attr(not(test), deny(clippy::unwrap_used))]

mod config;
mod dht_service;
mod error;
mod extractors;
mod handlers;
mod http_server;
mod index;
mod quota_config;
mod rate_limiting;
mod real_ip;
mod response;

use std::{
    net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpListener, ToSocketAddrs},
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use anyhow::anyhow;
use axum::{extract::DefaultBodyLimit, http::HeaderName, Router};

use tower_http::{cors::CorsLayer, timeout::RequestBodyDeadlineLayer, trace::TraceLayer};
use tracing::info;

use pakrr::{
    dht::{DhtClient, DhtConfig},
    extra::lmdb_cache::LmdbCache,
    Timestamp, PAKRR_DHT_STORED_NODES, PAKRR_INVALID_SIGNED_PACKET_SEQ,
};
use url::Url;

use config::{GatewayConfig, CACHE_DIR};
use dht_service::DhtService;
use http_server::HttpServer;
use real_ip::ClientIdentity;

pub use config::ClientIdentityConfig;
/// IP network used in [`ClientIdentityConfig::HttpHeader::trusted_proxies`].
pub use ipnet::IpNet;
pub use quota_config::{RequestCountQuota, TimeUnit};
pub use rate_limiting::RateLimiterConfig;

const HTTP_REQUEST_BODY_TIMEOUT: Duration = Duration::from_secs(30);

/// A builder for Pakrr [Gateway]
pub struct GatewayBuilder {
    config: GatewayConfig,
    dht: DhtConfig,
}

impl GatewayBuilder {
    fn from_config(config: GatewayConfig) -> Self {
        Self {
            dht: dht_config(&config),
            config,
        }
    }

    /// Set the port for the HTTP endpoint.
    pub fn http_port(&mut self, port: u16) -> &mut Self {
        self.config.http.port = port;

        self
    }

    /// Set the maximum number of simultaneous HTTP connections.
    ///
    /// Defaults to `1_024`.
    pub fn http_max_connections(&mut self, max_connections: usize) -> &mut Self {
        self.config.http.max_connections = max_connections;

        self
    }

    /// Set the maximum age of an HTTP connection, in seconds.
    ///
    /// Defaults to `300`.
    pub fn http_max_connection_age_seconds(&mut self, seconds: u64) -> &mut Self {
        self.config.http.max_connection_age_seconds = seconds;

        self
    }

    /// Set how HTTP requests identify clients for IP-based rate limits.
    ///
    /// Defaults to the TCP peer address. Header mode requires a nonempty proxy
    /// allowlist and exactly one valid client IP header on every request,
    /// including when rate limiting is disabled. Invalid settings fail at startup.
    ///
    /// # Examples
    ///
    /// ```
    /// use pakrr_gateway::{ClientIdentityConfig, IpNet, Gateway};
    ///
    /// let proxy: IpNet = "127.0.0.1/32".parse()?;
    /// let mut builder = Gateway::builder();
    /// builder.client_identity(ClientIdentityConfig::HttpHeader {
    ///     header: "X-Real-IP".into(),
    ///     trusted_proxies: vec![proxy],
    /// });
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn client_identity(&mut self, identity: ClientIdentityConfig) -> &mut Self {
        self.config.http.client_identity = identity;
        self
    }

    /// Set the storage directory.
    ///
    /// This Gateway's cache will be stored in a subdirectory (`pakrr-cache`) inside
    /// that storage directory
    ///
    /// Defaults to the path to the user's data directory
    pub fn storage(&mut self, storage: PathBuf) -> &mut Self {
        self.cache_path(storage)
    }

    /// Set the cache directory.
    ///
    /// This Gateway's cache will be stored in a subdirectory (`pakrr-cache`) inside
    /// that directory.
    ///
    /// Defaults to a temporary directory.
    pub fn cache_path(&mut self, path: PathBuf) -> &mut Self {
        self.config.cache.path = Some(path);

        self
    }

    /// See [pakrr::ClientBuilder::cache_size]
    ///
    /// Defaults to `1_000_000`
    pub fn cache_size(&mut self, size: usize) -> &mut Self {
        self.config.cache.size = size;

        self
    }

    /// Set the minimum TTL for cached packets, in seconds.
    ///
    /// Defaults to [`pakrr::DEFAULT_MINIMUM_TTL`].
    pub fn minimum_ttl(&mut self, ttl: u32) -> &mut Self {
        self.config.cache.minimum_ttl = ttl;

        self
    }

    /// Set the maximum TTL for cached packets, in seconds.
    ///
    /// Defaults to [`pakrr::DEFAULT_MAXIMUM_TTL`].
    pub fn maximum_ttl(&mut self, ttl: u32) -> &mut Self {
        self.config.cache.maximum_ttl = ttl;

        self
    }

    /// Disable the rate limiter.
    ///
    /// Useful when running in a local test network.
    pub fn disable_rate_limiter(&mut self) -> &mut Self {
        self.config.rate_limiter = None;

        self
    }

    /// Set the [RateLimiterConfig].
    ///
    /// Defaults to [RateLimiterConfig::default].
    pub fn rate_limiter_config(&mut self, config: RateLimiterConfig) -> &mut Self {
        self.config.rate_limiter = Some(config);

        self
    }

    /// Allows mutating the DHT configuration.
    pub fn dht<F>(&mut self, f: F) -> &mut Self
    where
        F: FnOnce(&mut DhtConfig) -> &mut DhtConfig,
    {
        f(&mut self.dht);

        self
    }

    /// Set the UDP port of the internal DHT node.
    ///
    /// When omitted, the DHT implementation picks an ephemeral port.
    pub fn dht_port(&mut self, port: u16) -> &mut Self {
        self.config.nostrline.port = Some(port);
        self.dht.port = Some(port);

        self
    }

    /// Set the known public IPv4 address of the internal DHT node.
    ///
    /// Used to generate a BEP 42 secure node ID.
    pub fn public_ip(&mut self, public_ip: Ipv4Addr) -> &mut Self {
        self.config.nostrline.public_ip = Some(public_ip);
        self.dht.public_ip = Some(public_ip);

        self
    }

    /// Run the internal DHT node in server mode from startup.
    ///
    /// This lets other DHT nodes use this gateway as a bootstrap node. When
    /// disabled, the DHT node uses nostrline's adaptive mode.
    pub fn bootstrap_node(&mut self, enabled: bool) -> &mut Self {
        self.config.nostrline.bootstrap_node = enabled;
        self.dht.server_mode = enabled;

        self
    }

    /// Set the DHT nodes used to bootstrap discovery.
    ///
    /// This replaces the default bootstrap list. Pass an empty slice to start
    /// a bootstrap node for an isolated network.
    pub fn bootstrap<T: ToSocketAddrs>(&mut self, bootstrap: &[T]) -> &mut Self {
        self.dht.bootstrap = Some(to_socket_address_v4(bootstrap));

        self
    }

    /// Set the maximum request timeout for DHT requests.
    pub fn request_timeout(&mut self, timeout: Duration) -> &mut Self {
        self.dht.request_timeout = timeout;

        self
    }

    /// Run a Pakrr gateway with the provided configuration.
    ///
    /// # Safety
    /// This method is marked as unsafe because it uses `LmdbCache`, which can lead to
    /// undefined behavior if the lock file is corrupted or improperly handled.
    pub async unsafe fn run(self) -> anyhow::Result<Gateway> {
        unsafe { self.run_with_http_bind(Ipv4Addr::UNSPECIFIED).await }
    }

    async unsafe fn run_with_http_bind(mut self, http_bind_ip: Ipv4Addr) -> anyhow::Result<Gateway> {
        let config = self.config;
        tracing::debug!(?config, "Pakrr server config");
        let http_limits = http_server::Limits::from(&config.http);
        let identity = ClientIdentity::from_config(config.http.client_identity)?;

        let cache_path = config
            .cache
            .path
            .unwrap_or_else(|| {
                tracing::warn!("Cache path is not configured, running ephemeral Gateway");
                std::env::temp_dir().join(Timestamp::now().to_string())
            })
            .join(CACHE_DIR);

        let cache = Arc::new(LmdbCache::open(&cache_path, config.cache.size)?);

        let rate_limiters =
            build_rate_limiters(config.rate_limiter.as_ref(), &mut self.dht).await?;

        let dht_client = DhtClient::build(self.dht)?;

        let listener = TcpListener::bind((http_bind_ip, config.http.port))?;
        // Tokio requires a non-blocking listener when converting from std.
        listener.set_nonblocking(true)?;

        let node_address = dht_client.info().await.local_addr();
        let gateway_address = listener.local_addr()?;

        info!("Cache path: {cache_path:?}");
        info!("Running as a DHT node on {node_address}");
        info!("Running as a gateway on TCP socket {gateway_address}");

        let dht = DhtService::new(
            config.cache.minimum_ttl,
            config.cache.maximum_ttl,
            cache,
            dht_client,
            rate_limiters.user_dht,
        );
        let state = AppState { dht };
        let app = create_app(state, rate_limiters.http);
        let http_server = HttpServer::spawn(listener, app, http_limits, identity)?;

        Ok(Gateway {
            http_server,
            gateway_address,
        })
    }
}

/// A running instance of a Pakrr gateway server.
pub struct Gateway {
    http_server: HttpServer,
    gateway_address: SocketAddr,
}

impl Gateway {
    /// Create a builder for running a [Gateway]
    pub fn builder() -> GatewayBuilder {
        GatewayBuilder::from_config(GatewayConfig::default())
    }

    /// Create a builder from a configuration file.
    ///
    /// The returned builder can be further customized before calling
    /// [`GatewayBuilder::run`].
    pub async fn builder_from_config_file(
        config_path: impl AsRef<Path>,
    ) -> anyhow::Result<GatewayBuilder> {
        let config = GatewayConfig::load(config_path).await?;
        Ok(GatewayBuilder::from_config(config))
    }

    /// Run a [Gateway] with a configuration file path.
    ///
    /// # Safety
    /// Homeserver uses LMDB, opening which is marked [unsafe](https://docs.rs/heed/latest/heed/struct.EnvOpenOptions.html#safety-1),
    /// because the possible Undefined Behavior (UB) if the lock file is broken.
    pub async unsafe fn run_with_config_file(
        config_path: impl AsRef<Path>,
    ) -> anyhow::Result<Self> {
        let builder = Self::builder_from_config_file(config_path).await?;
        unsafe { builder.run().await }
    }

    /// Run an ephemeral Pakrr gateway on a random port number for testing purposes.
    /// Binds to `127.0.0.1`.
    /// # Arguments
    /// * `bootstrap` - DHT node addresses used for bootstrapping.
    ///
    /// # Safety
    /// Homeserver uses LMDB, opening which is marked [unsafe](https://docs.rs/heed/latest/heed/struct.EnvOpenOptions.html#safety-1),
    /// because the possible Undefined Behavior (UB) if the lock file is broken.
    pub async fn run_test<T: ToSocketAddrs>(bootstrap: &[T]) -> anyhow::Result<Self> {
        Self::run_test_on_port(bootstrap, 0).await
    }

    async fn run_test_on_port<T: ToSocketAddrs>(
        bootstrap: &[T],
        http_port: u16,
    ) -> anyhow::Result<Self> {
        let mut builder = Self::builder();
        builder
            .http_port(http_port)
            .disable_rate_limiter()
            .request_timeout(Duration::from_millis(100));
        builder.dht.bootstrap = Some(to_socket_address_v4(bootstrap));
        builder.dht.server_mode = true;
        builder.dht.bind_address = Some(Ipv4Addr::LOCALHOST);

        unsafe { builder.run_with_http_bind(Ipv4Addr::LOCALHOST).await }
    }

    /// Run a Pakrr testnet gateway with HTTP bound to `127.0.0.1:15411`.
    ///
    /// # Safety
    /// Homeserver uses LMDB, opening which is marked [unsafe](https://docs.rs/heed/latest/heed/struct.EnvOpenOptions.html#safety-1),
    /// because the possible Undefined Behavior (UB) if the lock file is broken.
    #[cfg(feature = "testnet")]
    pub async unsafe fn run_testnet() -> anyhow::Result<Self> {
        let testnet = nostrline::Testnet::new(10)?;

        // Leaking the testnet to avoid dropping and shutting them down.
        for node in testnet.nodes {
            Box::leak(Box::new(node));
        }

        Self::run_test_on_port(&testnet.bootstrap, 15411).await
    }

    /// Returns the HTTP socket address of the gateway.
    pub fn gateway_address(&self) -> SocketAddr {
        self.gateway_address
    }

    /// Returns the localhost URL of the HTTP server.
    pub fn local_url(&self) -> Url {
        Url::parse(&format!("http://localhost:{}", self.gateway_address.port()))
            .expect("local_url should be formatted fine")
    }

    /// Shutdown the gateway server.
    pub fn shutdown(&self) {
        self.http_server.shutdown();
    }
}

fn dht_config(config: &GatewayConfig) -> DhtConfig {
    let mut dht_config = DhtConfig::default();
    dht_config.port = config.nostrline.port;
    dht_config.public_ip = config.nostrline.public_ip;
    dht_config.server_mode = config.nostrline.bootstrap_node;
    dht_config.request_timeout = Duration::from_secs(config.nostrline.request_timeout_seconds);
    if let Some(bootstrap) = &config.nostrline.bootstrap {
        let bootstrap: Vec<&str> = bootstrap.iter().map(String::as_str).collect();
        dht_config.bootstrap = Some(to_socket_address_v4(&bootstrap));
    }
    dht_config
}

struct RateLimiters {
    http: Option<rate_limiting::IpRateLimiter>,
    user_dht: Option<rate_limiting::UserDhtRateLimiter>,
}

async fn build_rate_limiters(
    rate_limiter_config: Option<&RateLimiterConfig>,
    dht_config: &mut DhtConfig,
) -> anyhow::Result<RateLimiters> {
    let Some(rate_limiter_config) = rate_limiter_config else {
        return Ok(RateLimiters {
            http: None,
            user_dht: None,
        });
    };

    let http = rate_limiting::IpRateLimiter::new(rate_limiter_config)
        .await
        .map_err(|e| anyhow!("Failed to build IpRateLimiter: {e}"))?;
    let user_dht = rate_limiting::UserDhtRateLimiter::new(rate_limiter_config)
        .await
        .map_err(|e| anyhow!("Failed to build UserDhtRateLimiter: {e}"))?;
    rate_limiting::DhtRateLimiter::install(dht_config, rate_limiter_config)
        .map_err(|e| anyhow!("Failed to build DhtRateLimiter: {e}"))?;

    Ok(RateLimiters {
        http: Some(http),
        user_dht: Some(user_dht),
    })
}

fn create_app(state: AppState, rate_limiter: Option<rate_limiting::IpRateLimiter>) -> Router {
    let mut router = Router::new()
        .route(
            "/{key}",
            axum::routing::get(crate::handlers::get).put(crate::handlers::put),
        )
        .route("/", axum::routing::get(crate::handlers::index))
        .with_state(state)
        .layer(DefaultBodyLimit::max(1104))
        .layer(RequestBodyDeadlineLayer::new(HTTP_REQUEST_BODY_TIMEOUT))
        .layer(cors_layer())
        .layer(TraceLayer::new_for_http());

    if let Some(rate_limiter) = rate_limiter {
        router = rate_limiter.layer(router);
    }

    router
}

fn cors_layer() -> CorsLayer {
    let invalid_signed_packet_seq_header =
        HeaderName::from_bytes(PAKRR_INVALID_SIGNED_PACKET_SEQ.as_bytes())
            .expect("Pakrr invalid signed packet seq header name is valid");
    let dht_stored_nodes_header = HeaderName::from_bytes(PAKRR_DHT_STORED_NODES.as_bytes())
        .expect("Pakrr DHT stored nodes header name is valid");

    CorsLayer::very_permissive()
        .expose_headers([invalid_signed_packet_seq_header, dht_stored_nodes_header])
}

fn to_socket_address_v4<T: ToSocketAddrs>(bootstrap: &[T]) -> Vec<SocketAddrV4> {
    bootstrap
        .iter()
        .flat_map(|address| {
            address.to_socket_addrs().map(|addresses| {
                addresses
                    .filter_map(|address| match address {
                        SocketAddr::V4(address) => Some(address),
                        SocketAddr::V6(_) => None,
                    })
                    .collect::<Box<[_]>>()
            })
        })
        .flatten()
        .collect()
}

#[derive(Debug, Clone)]
pub(crate) struct AppState {
    pub(crate) dht: DhtService,
}

#[cfg(test)]
mod tests {
    use std::{net::Ipv4Addr, num::NonZeroU32, path::PathBuf, time::Duration};

    use http::StatusCode;
    use pakrr::{
        Keypair, SignedPacket, Timestamp, PAKRR_DHT_STORED_NODES, PAKRR_INVALID_SIGNED_PACKET_SEQ,
    };

    use super::{dht_config, to_socket_address_v4, RateLimiterConfig, Gateway, RequestCountQuota};

    #[tokio::test]
    async fn gateway_applies_configured_peer_filter_before_dht_quota() {
        use std::{net::SocketAddrV4, sync::Arc};

        #[derive(Debug)]
        struct AllowPeer(SocketAddrV4);

        impl pakrr::dht::RequestFilter for AllowPeer {
            fn allow_request(&self, from: SocketAddrV4) -> bool {
                from == self.0
            }
        }

        let allowed = "127.0.0.1:10001".parse().unwrap();
        let denied = "127.0.0.1:10002".parse().unwrap();
        let mut builder = Gateway::builder();
        builder.dht(|config| {
            config.request_filter = Some(Arc::new(AllowPeer(allowed)));
            config
        });
        builder.rate_limiter_config(RateLimiterConfig {
            dht_quota: "1r/h".parse().unwrap(),
            ..Default::default()
        });

        super::build_rate_limiters(builder.config.rate_limiter.as_ref(), &mut builder.dht)
            .await
            .unwrap();
        let filter = builder.dht.request_filter.unwrap();
        assert!(!filter.allow_request(denied));
        assert!(
            filter.allow_request(allowed),
            "denial consumed the shared IP quota"
        );
        assert!(!filter.allow_request(allowed));
    }

    #[tokio::test]
    async fn run_test_binds_http_to_loopback() {
        let gateway = Gateway::run_test::<std::net::SocketAddrV4>(&[])
            .await
            .unwrap();
        let address = gateway.gateway_address();
        assert_eq!(address.ip(), Ipv4Addr::LOCALHOST);
        assert_ne!(address.port(), 0);
        gateway.shutdown();
    }

    #[test]
    fn gateway_dht_timeout_defaults_when_omitted() {
        let default_config = crate::config::GatewayConfig::default();
        assert_eq!(
            dht_config(&default_config).request_timeout,
            Duration::from_secs(2)
        );

        for input in ["", "[nostrline]\nport = 6881"] {
            let config: crate::config::GatewayConfig = toml::from_str(input).unwrap();
            assert_eq!(dht_config(&config).request_timeout, Duration::from_secs(2));
        }
    }

    #[test]
    fn gateway_dht_timeout_uses_configured_seconds() {
        let config: crate::config::GatewayConfig =
            toml::from_str("[nostrline]\nrequest_timeout_seconds = 7").unwrap();

        assert_eq!(dht_config(&config).request_timeout, Duration::from_secs(7));
    }

    #[test]
    fn gateway_config_maps_public_ip_to_dht() {
        let config: crate::config::GatewayConfig = toml::from_str(
            r#"
[nostrline]
public_ip = "203.0.113.10"
"#,
        )
        .unwrap();

        assert_eq!(
            dht_config(&config).public_ip,
            Some(Ipv4Addr::new(203, 0, 113, 10))
        );
    }

    #[test]
    fn gateway_config_maps_bootstrap_to_dht() {
        let config: crate::config::GatewayConfig = toml::from_str(
            r#"
[nostrline]
bootstrap = ["203.0.113.10:6881", "203.0.113.20:6882"]
"#,
        )
        .unwrap();

        assert_eq!(
            dht_config(&config).bootstrap,
            Some(vec![
                "203.0.113.10:6881".parse().unwrap(),
                "203.0.113.20:6882".parse().unwrap(),
            ])
        );
    }

    #[test]
    fn bootstrap_node_enables_dht_server_mode() {
        let config: crate::config::GatewayConfig =
            toml::from_str("[nostrline]\nbootstrap_node = true").unwrap();

        assert!(dht_config(&config).server_mode);
    }

    #[test]
    fn dht_server_mode_is_disabled_by_default() {
        let config = crate::config::GatewayConfig::default();

        assert!(!dht_config(&config).server_mode);
    }

    #[test]
    fn bootstrap_node_can_use_an_isolated_bootstrap_list() {
        let config: crate::config::GatewayConfig =
            toml::from_str("[nostrline]\nbootstrap_node = true\nbootstrap = []").unwrap();

        let dht_config = dht_config(&config);
        assert!(dht_config.server_mode);
        assert_eq!(dht_config.bootstrap, Some(vec![]));
    }

    #[test]
    fn builder_overrides_bootstrap_settings() {
        let mut builder = Gateway::builder();
        builder
            .bootstrap_node(true)
            .bootstrap(&["127.0.0.1:6881"])
            .dht_port(6882)
            .public_ip(Ipv4Addr::new(203, 0, 113, 10));

        assert!(builder.dht.server_mode);
        assert_eq!(
            builder.dht.bootstrap,
            Some(vec!["127.0.0.1:6881".parse().unwrap()])
        );
        assert_eq!(builder.dht.port, Some(6882));
        assert_eq!(builder.dht.public_ip, Some(Ipv4Addr::new(203, 0, 113, 10)));
    }

    #[test]
    fn storage_path_gets_the_cache_subdirectory_once() {
        let mut builder = Gateway::builder();
        builder.storage(PathBuf::from("/var/lib/pakrr-gateway"));

        assert_eq!(
            builder.config.cache.path,
            Some(PathBuf::from("/var/lib/pakrr-gateway"))
        );
    }

    #[tokio::test]
    async fn cors_exposes_invalid_signed_packet_seq_header() {
        let testnet = nostrline::Testnet::new(2).unwrap();
        let gateway = run_rate_limited_gateway(&testnet).await;

        let response = reqwest::Client::new()
            .get(gateway.local_url())
            .header("Origin", "https://example.com")
            .send()
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);

        let exposed_headers = response
            .headers()
            .get("access-control-expose-headers")
            .unwrap()
            .to_str()
            .unwrap();

        assert!(exposed_headers.split(',').any(|header| header
            .trim()
            .eq_ignore_ascii_case(PAKRR_INVALID_SIGNED_PACKET_SEQ)));
        assert!(exposed_headers
            .split(',')
            .any(|header| header.trim().eq_ignore_ascii_case(PAKRR_DHT_STORED_NODES)));

        gateway.shutdown();
    }

    #[tokio::test]
    async fn user_dht_rate_limit_only_blocks_dht_operations() {
        let testnet = nostrline::Testnet::new(2).unwrap();
        let gateway = run_rate_limited_gateway(&testnet).await;
        let http = reqwest::Client::new();
        let keypair = Keypair::random();
        let signed_packet = signed_packet(&keypair);
        let gateway_url = gateway.local_url();

        let put_response = http
            .put(gateway_url.join(&keypair.public_key().to_string()).unwrap())
            .body(signed_packet.to_gateway_payload())
            .send()
            .await
            .unwrap();
        assert_eq!(put_response.status(), StatusCode::NO_CONTENT);
        put_response
            .headers()
            .get(PAKRR_DHT_STORED_NODES)
            .unwrap()
            .to_str()
            .unwrap()
            .parse::<u32>()
            .unwrap();

        let local_cache_response = http
            .get(
                gateway_url
                    .join(&format!("{}?policy=CacheOnly", keypair.public_key()))
                    .unwrap(),
            )
            .send()
            .await
            .unwrap();
        assert_eq!(local_cache_response.status(), StatusCode::OK);

        let cache_first_response = http
            .get(
                gateway_url
                    .join(&format!("{}?policy=CacheFirst", keypair.public_key()))
                    .unwrap(),
            )
            .send()
            .await
            .unwrap();
        assert_eq!(cache_first_response.status(), StatusCode::OK);

        let dht_response = http
            .get(
                gateway_url
                    .join(&format!("{}?policy=NetworkOnly", keypair.public_key()))
                    .unwrap(),
            )
            .send()
            .await
            .unwrap();
        assert_eq!(dht_response.status(), StatusCode::TOO_MANY_REQUESTS);

        gateway.shutdown();
    }

    #[tokio::test]
    async fn trusted_header_controls_user_dht_rate_limits() {
        let testnet = nostrline::Testnet::new(2).unwrap();
        let gateway = run_rate_limited_gateway_with_identity(
            &testnet,
            crate::ClientIdentityConfig::HttpHeader {
                header: "CF-Connecting-IP".into(),
                trusted_proxies: vec!["127.0.0.1/32".parse().unwrap()],
            },
        )
        .await;
        let http = reqwest::Client::new();
        for (ip, expected) in [
            ("198.51.100.1", StatusCode::NO_CONTENT),
            ("::ffff:198.51.100.1", StatusCode::TOO_MANY_REQUESTS),
            ("2001:db8::1", StatusCode::NO_CONTENT),
            ("2001:db8::1", StatusCode::TOO_MANY_REQUESTS),
        ] {
            let keypair = Keypair::random();
            let response = http
                .put(
                    gateway
                        .local_url()
                        .join(&keypair.public_key().to_string())
                        .unwrap(),
                )
                .header("cf-connecting-ip", ip)
                .body(signed_packet(&keypair).to_gateway_payload())
                .send()
                .await
                .unwrap();
            assert_eq!(response.status(), expected, "{ip}");
            let _ = response.bytes().await.unwrap();
        }
        gateway.shutdown();
    }

    #[tokio::test]
    async fn builder_rejects_invalid_identity_before_starting_gateway() {
        for (header, trusted_proxies, invalid_field) in [
            ("X-Real-IP", vec![], "trusted_proxies"),
            ("", vec!["127.0.0.1/32"], "header"),
            ("bad header", vec!["127.0.0.1/32"], "header"),
            ("bad:header", vec!["127.0.0.1/32"], "header"),
        ] {
            let mut builder = Gateway::builder();
            builder.client_identity(crate::ClientIdentityConfig::HttpHeader {
                header: header.into(),
                trusted_proxies: trusted_proxies
                    .into_iter()
                    .map(|network| network.parse().unwrap())
                    .collect(),
            });
            let result = unsafe { builder.run().await };
            match result {
                Err(error) => assert!(error
                    .to_string()
                    .contains(&format!("http.client_identity.{invalid_field}"))),
                Ok(gateway) => {
                    gateway.shutdown();
                    panic!("invalid client identity must fail at startup");
                }
            }
        }
    }

    async fn run_rate_limited_gateway(testnet: &nostrline::Testnet) -> Gateway {
        run_rate_limited_gateway_with_identity(testnet, crate::ClientIdentityConfig::default())
            .await
    }

    async fn run_rate_limited_gateway_with_identity(
        testnet: &nostrline::Testnet,
        identity: crate::ClientIdentityConfig,
    ) -> Gateway {
        let storage = std::env::temp_dir().join(format!("pakrr-gateway-{}", Timestamp::now()));
        let mut builder = Gateway::builder();
        builder
            .cache_size(10)
            .client_identity(identity)
            .http_port(0)
            .storage(storage)
            .rate_limiter_config(RateLimiterConfig {
                quota: "60r/s".parse::<RequestCountQuota>().unwrap(),
                burst: NonZeroU32::new(100),
                dht_quota: "60r/s".parse::<RequestCountQuota>().unwrap(),
                dht_burst: NonZeroU32::new(100),
                user_dht_quota: "1r/h".parse::<RequestCountQuota>().unwrap(),
                user_dht_burst: NonZeroU32::new(1),
            })
            .request_timeout(Duration::from_millis(100))
            .dht(|config| {
                config.bootstrap = Some(to_socket_address_v4(&testnet.bootstrap));
                config.bind_address = Some(Ipv4Addr::LOCALHOST);
                config
            });

        unsafe { builder.run().await.unwrap() }
    }

    fn signed_packet(keypair: &Keypair) -> SignedPacket {
        SignedPacket::builder()
            .txt(
                "example.com".try_into().unwrap(),
                "rate-limited".try_into().unwrap(),
                300,
            )
            .sign(keypair)
            .unwrap()
    }
}
