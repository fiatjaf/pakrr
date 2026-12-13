#[cfg(dht)]
use std::net::{SocketAddr, SocketAddrV4, ToSocketAddrs};
use std::{sync::Arc, time::Duration};

#[cfg(feature = "gateways")]
use url::Url;

#[cfg(dht)]
use crate::dht::DhtConfig;
use crate::{Cache, DEFAULT_CACHE_SIZE, DEFAULT_MAXIMUM_TTL, DEFAULT_MINIMUM_TTL};

use crate::{errors::BuildError, Client};

#[cfg(feature = "endpoints")]
pub const DEFAULT_MAX_RECURSION_DEPTH: u8 = 7;

/// Default timeout for an individual DHT peer request.
pub const DEFAULT_DHT_REQUEST_TIMEOUT: Duration = Duration::from_secs(2);
/// Default timeout for a gateway HTTP request, including its DHT lookup.
pub const DEFAULT_GATEWAY_REQUEST_TIMEOUT: Duration = Duration::from_secs(5);
/// Legacy timeout constant, retained for compatibility.
#[deprecated(note = "use DEFAULT_DHT_REQUEST_TIMEOUT or DEFAULT_GATEWAY_REQUEST_TIMEOUT instead")]
pub const DEFAULT_REQUEST_TIMEOUT: Duration = DEFAULT_GATEWAY_REQUEST_TIMEOUT;

/// Configuration used to build a [`Client`].
#[derive(Clone)]
pub(crate) struct Config {
    /// Configures the [`crate::InMemoryCache`] size if no [`Self::cache`] is set.
    ///
    /// Defaults to [`DEFAULT_CACHE_SIZE`].
    pub cache_size: usize,
    /// Used as the `min` parameter in [`crate::SignedPacket::expires_in`].
    ///
    /// Defaults to [`DEFAULT_MINIMUM_TTL`].
    pub minimum_ttl: u32,
    /// Used as the `max` parameter in [`crate::SignedPacket::expires_in`].
    ///
    /// Defaults to [`DEFAULT_MAXIMUM_TTL`].
    pub maximum_ttl: u32,
    /// Custom [`Cache`] implementation. Defaults to [`crate::InMemoryCache`].
    pub cache: Option<Arc<dyn Cache>>,

    #[cfg(dht)]
    pub dht: Option<DhtConfig>,

    /// Pakrr [gateway](https://github.com/fiatjaf/pakrr/blob/main/design/gateways.md) URLs.
    #[cfg(gateways)]
    pub gateways: Option<Vec<Url>>,
    /// Custom HTTP client used for gateway requests.
    #[cfg(gateways)]
    pub reqwest_client: Option<reqwest::Client>,

    /// Timeout used when creating or recreating the DHT configuration.
    pub dht_request_timeout: Duration,
    /// Timeout for each gateway HTTP request.
    pub gateway_request_timeout: Duration,

    #[cfg(feature = "endpoints")]
    pub max_recursion_depth: u8,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            cache_size: DEFAULT_CACHE_SIZE,
            minimum_ttl: DEFAULT_MINIMUM_TTL,
            maximum_ttl: DEFAULT_MAXIMUM_TTL,
            cache: None,

            #[cfg(dht)]
            dht: Some(make_dht_config(DEFAULT_DHT_REQUEST_TIMEOUT)),

            #[cfg(gateways)]
            gateways: Some(
                crate::DEFAULT_GATEWAYS
                    .iter()
                    .map(|s| {
                        Url::parse(s).expect("DEFAULT_GATEWAYS should be parsed to Url successfully.")
                    })
                    .collect(),
            ),
            #[cfg(gateways)]
            reqwest_client: None,

            dht_request_timeout: DEFAULT_DHT_REQUEST_TIMEOUT,
            gateway_request_timeout: DEFAULT_GATEWAY_REQUEST_TIMEOUT,

            #[cfg(feature = "endpoints")]
            max_recursion_depth: DEFAULT_MAX_RECURSION_DEPTH,
        }
    }
}

impl std::fmt::Debug for Config {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut debug_struct = f.debug_struct("Config");

        debug_struct.field("cache_size", &self.cache_size);
        debug_struct.field("minimum_ttl", &self.minimum_ttl);
        debug_struct.field("maximum_ttl", &self.maximum_ttl);
        debug_struct.field("cache", &self.cache);

        #[cfg(dht)]
        debug_struct.field("dht", &self.dht);
        #[cfg(dht)]
        #[cfg(gateways)]
        debug_struct.field(
            "gateways",
            &self
                .gateways
                .as_ref()
                .map(|urls| urls.iter().map(|url| url.as_str()).collect::<Vec<_>>()),
        );
        #[cfg(gateways)]
        debug_struct.field("reqwest_client", &self.reqwest_client);

        debug_struct.field("dht_request_timeout", &self.dht_request_timeout);
        debug_struct.field("gateway_request_timeout", &self.gateway_request_timeout);

        debug_struct.finish()
    }
}

/// A builder for constructing a [`Client`] with custom configuration.
#[derive(Debug, Default, Clone)]
pub struct ClientBuilder(Config);

impl ClientBuilder {
    /// Similar to a crate's `--no-default-features` option, this method removes the
    /// default [`Self::bootstrap`] and [`Self::gateways`], effectively disabling both
    /// the DHT and [gateways](https://github.com/fiatjaf/pakrr/blob/main/design/gateways.md).
    ///
    /// Use [`Self::gateways`] to configure custom gateways.
    ///
    /// Similarly, use [`Self::bootstrap`] or [`Self::dht`] to configure the DHT.
    pub fn no_default_network(&mut self) -> &mut Self {
        self.no_dht();
        self.no_gateways();

        self
    }

    /// Disable the DHT and use gateways only.
    pub fn no_dht(&mut self) -> &mut Self {
        #[cfg(dht)]
        {
            self.0.dht = None;
        }

        self
    }

    #[cfg(dht)]
    /// Creates a [`crate::dht::DhtConfig`] when absent and allows it to be mutated with a callback.
    pub fn dht<F>(&mut self, f: F) -> &mut Self
    where
        F: FnOnce(&mut DhtConfig) -> &mut DhtConfig,
    {
        let timeout = self.0.dht_request_timeout;
        let config = self.0.dht.get_or_insert_with(|| make_dht_config(timeout));
        f(config);

        self
    }

    /// Convenience method for setting the `bootstrap` nodes in [`Self::dht`].
    ///
    /// You can start a separate DHT network by setting this to an empty array.
    ///
    /// If you want to extend bootstrap nodes with more nodes, you can
    /// use [`Self::extra_bootstrap`].
    #[cfg(dht)]
    pub fn bootstrap<T: ToSocketAddrs>(&mut self, bootstrap: &[T]) -> &mut Self {
        self.dht(|config| {
            config.bootstrap = Some(to_socket_address_v4(bootstrap));
            config
        });

        self
    }

    #[cfg(dht)]
    /// Extend the DHT bootstrapping nodes.
    ///
    /// If you want to set (override) the DHT bootstrapping nodes,
    /// use [`Self::bootstrap`] directly.
    pub fn extra_bootstrap<T: ToSocketAddrs>(&mut self, bootstrap: &[T]) -> &mut Self {
        self.dht(|config| {
            let mut existing = config.bootstrap.clone().unwrap_or_default();
            existing.extend(to_socket_address_v4(bootstrap));
            config.bootstrap = Some(existing);
            config
        });

        self
    }

    /// Disable gateways and use only the DHT.
    pub fn no_gateways(&mut self) -> &mut Self {
        #[cfg(feature = "gateways")]
        {
            self.0.gateways = None;
        }

        self
    }

    /// Set a custom set of [gateways](https://github.com/fiatjaf/pakrr/blob/main/design/gateways.md).
    ///
    /// If you want to disable gateways, use [`Self::no_gateways`] instead.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidGatewayUrl`] if a gateway URL cannot be parsed or does not use
    /// the `http` or `https` scheme.
    #[cfg(feature = "gateways")]
    pub fn gateways<T: reqwest::IntoUrl + Clone>(
        &mut self,
        gateways: &[T],
    ) -> Result<&mut Self, InvalidGatewayUrl> {
        self.0.gateways = Some(into_urls(gateways)?);

        Ok(self)
    }

    #[cfg(feature = "gateways")]
    /// Extend the current [`Self::gateways`] with extra gateways.
    ///
    /// If you want to replace the configured gateways, use [`Self::gateways`] instead.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidGatewayUrl`] if a gateway URL cannot be parsed or does not use
    /// the `http` or `https` scheme.
    pub fn extra_gateways<T: reqwest::IntoUrl + Clone>(
        &mut self,
        gateways: &[T],
    ) -> Result<&mut Self, InvalidGatewayUrl> {
        if let Some(ref mut existing) = self.0.gateways {
            for gateway in into_urls(gateways)? {
                if !existing.contains(&gateway) {
                    existing.push(gateway)
                }
            }
        }

        Ok(self)
    }

    /// Set the cache capacity.
    ///
    /// If set to `0`, the cache is disabled.
    pub fn cache_size(&mut self, cache_size: usize) -> &mut Self {
        self.0.cache_size = cache_size;

        self
    }

    /// Set the minimum TTL value.
    ///
    /// Limits how soon a [`crate::SignedPacket`] is considered expired.
    pub fn minimum_ttl(&mut self, ttl: u32) -> &mut Self {
        self.0.minimum_ttl = ttl;
        self.0.maximum_ttl = self.0.maximum_ttl.max(ttl);

        self
    }

    /// Set the maximum TTL value.
    ///
    /// Limits how long it takes before a [`crate::SignedPacket`] is considered expired.
    pub fn maximum_ttl(&mut self, ttl: u32) -> &mut Self {
        self.0.maximum_ttl = ttl;
        self.0.minimum_ttl = self.0.minimum_ttl.min(ttl);

        self
    }

    /// Set a custom implementation of [`Cache`].
    ///
    /// A cache with a capacity of `0` is treated as disabled.
    ///
    /// Cache comparisons and writes are serialized within one client and its
    /// clones. Independently built clients sharing this cache have separate
    /// locks, and direct calls to [`Cache::put`] bypass those locks.
    ///
    /// If these writers can run concurrently, coordinate their operations in
    /// application code or use a cache whose `put` atomically preserves packet
    /// ordering and only advances `last_seen` for identical packets. The built-in
    /// caches do not enforce these ordering guarantees themselves.
    pub fn cache(&mut self, cache: Arc<dyn Cache>) -> &mut Self {
        self.0.cache = Some(cache);

        self
    }

    /// Set a custom [`reqwest::Client`] for gateway HTTP requests.
    ///
    /// The client's request timeout still comes from [`Self::gateway_request_timeout`],
    /// because gateway request timeouts are applied per request for native and
    /// WASM targets.
    #[cfg(gateways)]
    pub fn reqwest_client(&mut self, client: reqwest::Client) -> &mut Self {
        self.0.reqwest_client = Some(client);

        self
    }

    /// Set the timeout for both DHT peer requests and gateway HTTP requests.
    ///
    /// Later calls to the backend-specific timeout setters override only that
    /// backend. This method overrides both earlier backend-specific settings.
    #[deprecated(note = "use dht_request_timeout and gateway_request_timeout instead")]
    pub fn request_timeout(&mut self, timeout: Duration) -> &mut Self {
        self.dht_request_timeout(timeout);
        self.gateway_request_timeout(timeout);
        self
    }

    /// Set the timeout for individual DHT peer requests.
    ///
    /// Defaults to [`DEFAULT_DHT_REQUEST_TIMEOUT`]. This does not bound the
    /// total duration of a DHT operation or enable a disabled DHT backend.
    /// The value is also used if the DHT configuration is recreated later.
    pub fn dht_request_timeout(&mut self, timeout: Duration) -> &mut Self {
        self.0.dht_request_timeout = timeout;
        #[cfg(dht)]
        if let Some(config) = self.0.dht.as_mut() {
            config.request_timeout = timeout;
        }
        self
    }

    /// Set the timeout for each gateway HTTP request, including its DHT lookup.
    ///
    /// Defaults to [`DEFAULT_GATEWAY_REQUEST_TIMEOUT`]. This does not enable a
    /// disabled gateway backend.
    pub fn gateway_request_timeout(&mut self, timeout: Duration) -> &mut Self {
        self.0.gateway_request_timeout = timeout;
        self
    }

    #[cfg(feature = "endpoints")]
    /// Set the maximum recursion depth for [endpoint](https://github.com/fiatjaf/pakrr/blob/main/design/endpoints.md) resolution.
    ///
    /// Similar to BIND 9's [option](https://bind9.readthedocs.io/en/latest/reference.html#namedconf-statement-max-recursion-depth).
    ///
    /// Defaults to `7`.
    pub fn max_recursion_depth(&mut self, max_recursion_depth: u8) -> &mut Self {
        self.0.max_recursion_depth = max_recursion_depth;

        self
    }

    /// Build a [`Client`] with this builder's configuration.
    ///
    /// # Errors
    ///
    /// Returns [`BuildError`] if no network is configured or a configured backend
    /// cannot be constructed.
    pub fn build(&self) -> Result<Client, BuildError> {
        Client::new(self.0.clone())
    }
}

#[cfg(dht)]
fn make_dht_config(request_timeout: Duration) -> DhtConfig {
    DhtConfig {
        request_timeout,
        ..Default::default()
    }
}

#[cfg(dht)]
fn to_socket_address_v4<T: ToSocketAddrs>(bootstrap: &[T]) -> Vec<SocketAddrV4> {
    bootstrap
        .iter()
        .flat_map(|s| {
            s.to_socket_addrs().map(|addrs| {
                addrs
                    .filter_map(|addr| match addr {
                        SocketAddr::V4(addr_v4) => Some(addr_v4),
                        _ => None,
                    })
                    .collect::<Box<[_]>>()
            })
        })
        .flatten()
        .collect()
}

#[cfg(gateways)]
fn into_urls<T: reqwest::IntoUrl + Clone>(gateways: &[T]) -> Result<Vec<Url>, InvalidGatewayUrl> {
    gateways
        .iter()
        .map(|url| match url.clone().into_url() {
            Err(e) => Err(InvalidGatewayUrl::Parse(e)),
            Ok(url) => {
                if url.scheme() != "http" && url.scheme() != "https" {
                    Err(InvalidGatewayUrl::NotHttp(url.to_string()))
                } else {
                    Ok(url)
                }
            }
        })
        .collect::<Result<Vec<Url>, InvalidGatewayUrl>>()
}

#[cfg(gateways)]
#[derive(thiserror::Error, Debug)]
/// Errors returned when configuring gateway URLs for a [`Client`].
pub enum InvalidGatewayUrl {
    #[error("Failed to parse into a Url: {0}")]
    /// Failed to parse a URL.
    Parse(reqwest::Error),

    #[error("Gateways Urls should have `http` or `https`: {0}")]
    /// Gateway URL does not use the `http` or `https` scheme.
    NotHttp(String),
}

#[cfg(all(test, dht))]
mod tests {
    use super::*;

    #[test]
    fn default_backend_timeouts_are_independent() {
        let config = Config::default();
        let dht_config = config
            .dht
            .as_ref()
            .expect("dht should be enabled by default");

        assert_eq!(config.gateway_request_timeout, Duration::from_secs(5));
        assert_eq!(dht_config.request_timeout, Duration::from_secs(2));
        assert_eq!(DhtConfig::default().request_timeout, Duration::from_secs(2));
    }

    #[test]
    #[allow(deprecated)] // Verify compatibility of the legacy setter.
    fn recreated_dht_config_uses_current_client_timeout() {
        let timeout = Duration::from_secs(5);
        let mut builder = Client::builder();

        builder
            .request_timeout(timeout)
            .no_dht()
            .dht(|config| config);

        let dht_config = builder
            .0
            .dht
            .as_ref()
            .expect("dht config should be recreated");

        assert_eq!(dht_config.request_timeout, timeout);
    }

    #[test]
    #[allow(deprecated)] // Verify precedence of the legacy setter.
    fn backend_timeout_setters_override_only_their_backend() {
        let mut builder = Client::builder();
        builder
            .request_timeout(Duration::from_secs(9))
            .dht_request_timeout(Duration::from_secs(3));
        assert_eq!(builder.0.gateway_request_timeout, Duration::from_secs(9));
        assert_eq!(
            builder.0.dht.as_ref().unwrap().request_timeout,
            Duration::from_secs(3)
        );

        builder.gateway_request_timeout(Duration::from_secs(7));
        assert_eq!(
            builder.0.dht.as_ref().unwrap().request_timeout,
            Duration::from_secs(3)
        );
        assert_eq!(builder.0.gateway_request_timeout, Duration::from_secs(7));

        builder.request_timeout(Duration::from_secs(4));
        assert_eq!(
            builder.0.dht.as_ref().unwrap().request_timeout,
            Duration::from_secs(4)
        );
        assert_eq!(builder.0.gateway_request_timeout, Duration::from_secs(4));
    }

    #[test]
    fn disabled_dht_retains_its_timeout_without_being_enabled() {
        let mut builder = Client::builder();
        builder.no_dht().dht_request_timeout(Duration::from_secs(3));
        assert!(builder.0.dht.is_none());

        builder
            .gateway_request_timeout(Duration::from_secs(7))
            .dht(|config| config);
        assert_eq!(
            builder.0.dht.as_ref().unwrap().request_timeout,
            Duration::from_secs(3)
        );
    }
}

#[cfg(all(test, gateways))]
mod gateway_tests {
    use super::*;

    #[cfg(not(target_family = "wasm"))]
    #[tokio::test]
    async fn gateway_request_uses_its_timeout_instead_of_dht_timeout() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let app = axum::Router::new().route(
            "/{key}",
            axum::routing::put(|| async {
                tokio::time::sleep(Duration::from_millis(100)).await;
                axum::http::StatusCode::NO_CONTENT
            }),
        );
        let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let client = Client::builder()
            .no_default_network()
            .gateways(&[format!("http://{address}")])
            .unwrap()
            .gateway_request_timeout(Duration::from_secs(2))
            .dht_request_timeout(Duration::from_millis(1))
            .build()
            .unwrap();
        let packet = crate::SignedPacket::builder()
            .sign(&crate::Keypair::random())
            .unwrap();

        let result = client.publish(&packet).await;
        server.abort();
        assert!(result.is_ok(), "gateway publish failed: {result:?}");
    }

    #[test]
    #[allow(deprecated)] // Verify compatibility for gateway-only clients.
    fn gateway_only_client_keeps_independent_timeout() {
        let mut builder = Client::builder();
        builder.no_dht().dht_request_timeout(Duration::from_secs(1));
        assert_eq!(builder.0.gateway_request_timeout, Duration::from_secs(5));
        builder.gateway_request_timeout(Duration::from_secs(7));
        assert_eq!(builder.0.gateway_request_timeout, Duration::from_secs(7));
        builder.request_timeout(Duration::from_secs(4));
        assert_eq!(builder.0.gateway_request_timeout, Duration::from_secs(4));
    }

    #[test]
    fn custom_reqwest_client_is_stored() {
        let mut builder = Client::builder();
        builder.reqwest_client(reqwest::Client::new());

        assert!(builder.0.reqwest_client.is_some());
    }
}
