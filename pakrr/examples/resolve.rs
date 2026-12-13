//! This example shows how to resolve [ResourceRecord]s through DHT, gateways, or both.
//!
//! run this example from the project root:
//!     $ cargo run --example resolve <npub encoded key>

use clap::{Parser, ValueEnum};
use pakrr::{Client, PublicKey, ResolvePolicy};
use std::time::Instant;

#[derive(Parser)]
#[command(author, version, about, long_about = None)]
struct Cli {
    /// Pakrr public key (npub encoded) or a url where the TLD is a Pakrr key.
    public_key: String,
    /// Resolve from DHT only, Gateways only, or default to both.
    #[arg(value_enum)]
    mode: Option<Mode>,
    /// List of gateways (valid if mode is 'gateways' or 'both')
    #[arg(requires = "mode")]
    gateways: Option<Vec<String>>,
}

#[derive(Debug, Clone, ValueEnum)]
enum Mode {
    Dht,
    Gateways,
    Both,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter("pakrr=info")
        .init();

    let cli = Cli::parse();

    let public_key: PublicKey = cli
        .public_key
        .as_str()
        .try_into()
        .expect("Invalid npub encoded key");

    let mut builder = Client::builder();

    if let Some(gateways) = cli.gateways {
        builder.gateways(&gateways).unwrap();
    }
    match cli.mode.unwrap_or(Mode::Both) {
        Mode::Dht => {
            builder.no_gateways();
        }
        Mode::Gateways => {
            builder.no_dht();
        }
        Mode::Both => (),
    }

    let client = builder.build()?;

    println!("Resolving Pakrr: {} ...", cli.public_key);
    println!("\n=== COLD LOOKUP ===");
    resolve(&client, &public_key, ResolvePolicy::CacheFirst).await;

    println!("=== SUBSEQUENT LOOKUP ===");
    resolve(&client, &public_key, ResolvePolicy::CacheFirst).await;

    println!("Resolving most recent..");
    resolve(&client, &public_key, ResolvePolicy::NetworkOnly).await;

    Ok(())
}

async fn resolve(client: &Client, public_key: &PublicKey, policy: ResolvePolicy) {
    let start = Instant::now();

    match client.resolve(public_key, policy).await {
        Ok(signed_packet) => {
            println!(
                "\nResolved in {:?} milliseconds {}",
                start.elapsed().as_millis(),
                signed_packet
            );
        }
        Err(error) => {
            println!("\nFailed to resolve {}: {}", public_key, error);
        }
    }
}
