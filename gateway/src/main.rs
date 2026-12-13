use anyhow::Result;
use clap::Parser;
use std::path::PathBuf;
use tracing::info;

use pakrr_gateway::Gateway;

#[derive(Parser, Debug)]
#[command(version)]
struct Cli {
    /// Path to config file
    #[clap(short, long)]
    config: Option<PathBuf>,

    /// [tracing_subscriber::EnvFilter]
    #[clap(short, long)]
    tracing_env_filter: Option<String>,

    /// Run a Pakrr gateway on a local testnet (port 15411).
    #[cfg(feature = "testnet")]
    #[clap(long)]
    testnet: bool,
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Cli::parse();

    tracing_subscriber::fmt()
        .with_env_filter(
            args.tracing_env_filter
                .unwrap_or("pakrr_gateway=info,tower_http=debug".to_string()),
        )
        .init();

    let gateway = unsafe {
        #[cfg(feature = "testnet")]
        {
            if args.testnet {
                Gateway::run_testnet().await?
            } else if let Some(config_path) = args.config {
                Gateway::run_with_config_file(config_path).await?
            } else {
                Gateway::builder().run().await?
            }
        }

        #[cfg(not(feature = "testnet"))]
        {
            if let Some(config_path) = args.config {
                Gateway::run_with_config_file(config_path).await?
            } else {
                Gateway::builder().run().await?
            }
        }
    };

    shutdown_signal().await?;

    info!("shutdown");

    gateway.shutdown();

    Ok(())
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
