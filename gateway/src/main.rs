use anyhow::Result;
use clap::{ArgAction, Parser};
use std::{net::Ipv4Addr, path::PathBuf, time::Duration};
use tracing::info;

use pakrr_gateway::{Gateway, GatewayBuilder};

#[derive(Parser, Debug)]
#[command(version)]
struct Cli {
    /// Path to config file
    #[clap(short, long, env = "PAKRR_GATEWAY_CONFIG")]
    config: Option<PathBuf>,

    /// [tracing_subscriber::EnvFilter]
    #[clap(short, long, env = "PAKRR_GATEWAY_TRACING_ENV_FILTER")]
    tracing_env_filter: Option<String>,

    /// HTTP port to listen on
    #[clap(long, env = "PAKRR_GATEWAY_HTTP_PORT")]
    http_port: Option<u16>,

    /// Maximum number of simultaneous HTTP connections
    #[clap(long, env = "PAKRR_GATEWAY_HTTP_MAX_CONNECTIONS")]
    http_max_connections: Option<usize>,

    /// Maximum age of an HTTP connection, in seconds
    #[clap(long, env = "PAKRR_GATEWAY_HTTP_MAX_CONNECTION_AGE_SECONDS")]
    http_max_connection_age_seconds: Option<u64>,

    /// UDP port for the internal DHT node
    #[clap(long, env = "PAKRR_GATEWAY_DHT_PORT")]
    dht_port: Option<u16>,

    /// Known public IPv4 address of the internal DHT node
    #[clap(long, env = "PAKRR_GATEWAY_PUBLIC_IP")]
    public_ip: Option<Ipv4Addr>,

    /// Run the internal DHT node in server mode as a bootstrap node
    #[clap(
        long,
        env = "PAKRR_GATEWAY_BOOTSTRAP_NODE",
        action = ArgAction::Set,
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    bootstrap_node: Option<bool>,

    /// Comma-separated DHT bootstrap nodes (replaces the default list)
    #[clap(long, env = "PAKRR_GATEWAY_BOOTSTRAP", value_delimiter = ',')]
    bootstrap: Option<Vec<String>>,

    /// Do not bootstrap from any DHT nodes
    #[clap(long, env = "PAKRR_GATEWAY_NO_BOOTSTRAP")]
    no_bootstrap: bool,

    /// Maximum duration of an individual DHT request, in seconds
    #[clap(long, env = "PAKRR_GATEWAY_REQUEST_TIMEOUT_SECONDS")]
    request_timeout_seconds: Option<u64>,

    /// Directory for the persistent cache
    #[clap(long, env = "PAKRR_GATEWAY_CACHE_PATH")]
    cache_path: Option<PathBuf>,

    /// Maximum number of cached packets
    #[clap(long, env = "PAKRR_GATEWAY_CACHE_SIZE")]
    cache_size: Option<usize>,

    /// Minimum time before a cached packet is refreshed, in seconds
    #[clap(long, env = "PAKRR_GATEWAY_MINIMUM_TTL")]
    minimum_ttl: Option<u32>,

    /// Maximum time before a cached packet is refreshed, in seconds
    #[clap(long, env = "PAKRR_GATEWAY_MAXIMUM_TTL")]
    maximum_ttl: Option<u32>,

    /// Disable HTTP and DHT rate limiting
    #[clap(long, env = "PAKRR_GATEWAY_NO_RATE_LIMITER")]
    no_rate_limiter: bool,

    /// Run a Pakrr gateway on a local testnet (port 15411).
    #[cfg(feature = "testnet")]
    #[clap(long, env = "PAKRR_GATEWAY_TESTNET")]
    testnet: bool,
}

impl Cli {
    fn apply(&self, builder: &mut GatewayBuilder) {
        if let Some(port) = self.http_port {
            builder.http_port(port);
        }
        if let Some(max_connections) = self.http_max_connections {
            builder.http_max_connections(max_connections);
        }
        if let Some(seconds) = self.http_max_connection_age_seconds {
            builder.http_max_connection_age_seconds(seconds);
        }
        if let Some(port) = self.dht_port {
            builder.dht_port(port);
        }
        if let Some(public_ip) = self.public_ip {
            builder.public_ip(public_ip);
        }
        if let Some(enabled) = self.bootstrap_node {
            builder.bootstrap_node(enabled);
        }
        if self.no_bootstrap {
            builder.bootstrap::<&str>(&[]);
        } else if let Some(bootstrap) = &self.bootstrap {
            builder.bootstrap(bootstrap);
        }
        if let Some(seconds) = self.request_timeout_seconds {
            builder.request_timeout(Duration::from_secs(seconds));
        }
        if let Some(path) = &self.cache_path {
            builder.cache_path(path.clone());
        }
        if let Some(size) = self.cache_size {
            builder.cache_size(size);
        }
        if let Some(ttl) = self.minimum_ttl {
            builder.minimum_ttl(ttl);
        }
        if let Some(ttl) = self.maximum_ttl {
            builder.maximum_ttl(ttl);
        }
        if self.no_rate_limiter {
            builder.disable_rate_limiter();
        }
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Cli::parse();

    tracing_subscriber::fmt()
        .with_env_filter(
            args.tracing_env_filter
                .clone()
                .unwrap_or("pakrr_gateway=info,tower_http=debug".to_string()),
        )
        .init();

    let gateway = {
        #[cfg(feature = "testnet")]
        {
            if args.testnet {
                unsafe { Gateway::run_testnet().await? }
            } else {
                run_gateway(&args).await?
            }
        }

        #[cfg(not(feature = "testnet"))]
        {
            run_gateway(&args).await?
        }
    };

    shutdown_signal().await?;

    info!("shutdown");

    gateway.shutdown();

    Ok(())
}

async fn run_gateway(args: &Cli) -> Result<Gateway> {
    let mut builder = if let Some(config_path) = &args.config {
        Gateway::builder_from_config_file(config_path).await?
    } else {
        Gateway::builder()
    };
    args.apply(&mut builder);

    unsafe { builder.run().await }
}

#[cfg(unix)]
async fn shutdown_signal() -> tokio::io::Result<()> {
    use tokio::signal::unix::{signal, SignalKind};

    let mut terminate = signal(SignalKind::terminate())?;
    tokio::select! {
        result = tokio::signal::ctrl_c() => result,
        _ = terminate.recv() => Ok(()),
    }
}

#[cfg(not(unix))]
async fn shutdown_signal() -> tokio::io::Result<()> {
    tokio::signal::ctrl_c().await
}

#[cfg(test)]
mod tests {
    use super::Cli;
    use clap::Parser;
    use std::net::Ipv4Addr;

    #[test]
    fn parses_bootstrap_settings_from_flags() {
        let cli = Cli::try_parse_from([
            "pakrr-gateway",
            "--bootstrap-node",
            "--bootstrap",
            "node-a.example.com:6881,node-b.example.com:6882",
            "--dht-port",
            "6881",
            "--public-ip",
            "203.0.113.10",
        ])
        .unwrap();

        assert_eq!(cli.bootstrap_node, Some(true));
        assert_eq!(
            cli.bootstrap,
            Some(vec![
                "node-a.example.com:6881".to_string(),
                "node-b.example.com:6882".to_string(),
            ])
        );
        assert_eq!(cli.dht_port, Some(6881));
        assert_eq!(cli.public_ip, Some(Ipv4Addr::new(203, 0, 113, 10)));
    }

    #[test]
    fn bootstrap_node_can_be_disabled_explicitly() {
        let cli = Cli::try_parse_from(["pakrr-gateway", "--bootstrap-node=false"]).unwrap();

        assert_eq!(cli.bootstrap_node, Some(false));
    }

    #[test]
    fn parses_bootstrap_nodes_from_environment() {
        let key = "PAKRR_GATEWAY_BOOTSTRAP";
        std::env::set_var(key, "node-a.example.com:6881,node-b.example.com:6882");
        let parsed = Cli::try_parse_from(["pakrr-gateway"]);
        std::env::remove_var(key);

        assert_eq!(
            parsed.unwrap().bootstrap,
            Some(vec![
                "node-a.example.com:6881".to_string(),
                "node-b.example.com:6882".to_string(),
            ])
        );
    }
}
