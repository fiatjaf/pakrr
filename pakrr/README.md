# Pakrr

Pakrr is a fork of [pubky/pkarr](https://github.com/pubky/pkarr), adapted to
secp256k1 (BIP340 x-only) keys and the
[nostrline](https://github.com/fiatjaf/nostrline) DHT (like Mainline, but with secp256k1/Nostr keys).

This crate turns secp256k1 (BIP340 x-only) public keys into sovereign domain names. It creates
and verifies signed DNS packets, then publishes and resolves them through the
[nostrline DHT](https://github.com/fiatjaf/nostrline), HTTP gateways, or both.

## Installation

```bash
cargo add pakrr
```

The example below uses Tokio as its async runtime:

```bash
cargo add tokio --features macros,rt-multi-thread
```

## Quick Start

```rust,no_run
use pakrr::{Client, Keypair, ResolvePolicy, SignedPacket};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let keypair = Keypair::random();
    println!("Public key: {}", keypair.public_key());

    let packet = SignedPacket::builder()
        .txt("_hello".try_into()?, "world".try_into()?, 300)
        .sign(&keypair)?;

    let client = Client::builder().build()?;
    let stored_on = client.publish(&packet).await?;
    println!("Stored on at least {stored_on} DHT nodes");

    let resolved = client
        .resolve(&keypair.public_key(), ResolvePolicy::CacheFirst)
        .await?;
    println!("Resolved:\n{resolved}");

    Ok(())
}
```

The client API is asynchronous. Tokio is used here to run the example; on
native targets, Pakrr also supports other executors through `async_compat`.

## Choosing Features

| Use case | Command |
|----------|---------|
| Native application using DHT and gateways | `cargo add pakrr` |
| DHT only | `cargo add pakrr --no-default-features --features dht` |
| Gateway only or browser/WASM | `cargo add pakrr --no-default-features --features gateways` |
| Sign and verify packets without networking | `cargo add pakrr --no-default-features --features signed_packet` |
| Key generation and parsing only | `cargo add pakrr --no-default-features` |

The default `full-client` feature enables both DHT and gateway support. Browsers
cannot access the UDP DHT directly and must use `gateways`; WASI is not supported.
Optional features also provide persistent LMDB caching, endpoint discovery,
and reqwest integration. See the
[feature reference](https://github.com/fiatjaf/pakrr/blob/main/docs/features.md)
for the complete list.

## Next Steps

- [Quickstart](https://github.com/fiatjaf/pakrr/blob/main/docs/quickstart.md)
- [Integration guide](https://github.com/fiatjaf/pakrr/blob/main/docs/integration.md)
- [Examples](https://github.com/fiatjaf/pakrr/tree/main/pakrr/examples)
- [API documentation](https://docs.rs/pakrr/latest/pakrr/)
