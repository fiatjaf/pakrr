# Pakrr Features Reference

Pakrr uses Cargo feature flags to customize functionality for different use cases.

## Default Features

With a basic dependency declaration, you get the `full-client` feature:

```toml
[dependencies]
pakrr = "7"
```

This includes both DHT and gateway support, suitable for most server applications.

## Base API

### Key utilities

secp256k1 key utilities for identity management are always available, including
when default features are disabled.

```toml
pakrr = { version = "7", default-features = false }
```

Provides:
- `Keypair` - Generate and manage secp256k1 keypairs
- `PublicKey` - Handle public keys and derive NIP-19 `npub` identifiers

## Core Features

### `signed_packet`

DNS packet signing and verification.

```toml
pakrr = { version = "7", default-features = false, features = ["signed_packet"] }
```

Provides:
- `SignedPacket` - Create and verify signed DNS resource records

## Network Features

### `dht`

Direct nostrline DHT access for publishing and resolving records.

```toml
pakrr = { version = "7", default-features = false, features = ["dht"] }
```

**Not available in WASM environments.**

### `gateways`

HTTP gateway support for environments without direct DHT access.

```toml
pakrr = { version = "7", default-features = false, features = ["gateways"] }
```

**Required for WASM/browser applications.**

### `full-client` (default)

Both DHT and gateway support combined.

```toml
pakrr = "7"  # Equivalent to features = ["full-client"]
```

## Extra Features

### `endpoints`

RFC 9460 HTTPS/SVCB service discovery for resolving service endpoints.

This feature enables URLs like `https://<pakrr-key>` by implementing the full
[endpoints resolution algorithm](../design/endpoints.md). It recursively
interprets and resolves SVCB records - when a target points to another Pakrr
key, it fetches that packet and continues resolution. Records are sorted by
priority for failover and shuffled within priority levels for load balancing.

Returns an async `Stream` of endpoints. Downstream applications need `futures-lite`
(or equivalent) to consume the stream with `.next()` and `StreamExt`.

```toml
pakrr = { version = "7", features = ["endpoints"] }
```

### `lmdb-cache`

Persistent LMDB cache backend for the client.

```toml
pakrr = { version = "7", features = ["lmdb-cache"] }
```

This feature makes `pakrr::extra::lmdb_cache::LmdbCache` available. It does not
change the client's default in-memory cache; create an `LmdbCache` and pass it
to `ClientBuilder::cache()` to use it.

### `reqwest-resolve`

Implement `reqwest::dns::Resolve` trait for the Client. Enables `endpoints`.

```toml
pakrr = { version = "7", features = ["reqwest-resolve"] }
```

### `reqwest-builder`

Create a `reqwest::ClientBuilder` from the Pakrr Client. Enables `reqwest-resolve`.

```toml
pakrr = { version = "7", features = ["reqwest-builder"] }
```

## Feature Combinations

### `extra`

All extra features for native client applications. This enables `lmdb-cache`
and `reqwest-builder`; `reqwest-builder` enables `reqwest-resolve` and
`endpoints`.

```toml
pakrr = { version = "7", features = ["extra"] }
```

### `full`

Everything: `full-client` + `extra`.

```toml
pakrr = { version = "7", features = ["full"] }
```

## Decision Guide

| Use Case | Recommended Features |
|----------|---------------------|
| Server application | `full-client` (default) |
| Browser/WASM | `gateways` only |
| Key handling only | `default-features = false` |
| Packet signing only | `signed_packet` |
| With persistent cache | `lmdb-cache` |
| Service discovery | `endpoints` |
| HTTP client integration | `reqwest-builder` |
| Everything | `full` |

## Platform Compatibility

| Feature | Native | WASM |
|---------|--------|------|
| Base key API | Yes | Yes |
| `signed_packet` | Yes | Yes |
| `dht` | Yes | No |
| `gateways` | Yes | Yes |
| `lmdb-cache` | Yes | No |
| `endpoints` | Yes | Yes |

## Minimal Configurations

**Smallest footprint (key utilities only):**
```toml
pakrr = { version = "7", default-features = false }
```

**WASM browser client:**
```toml
pakrr = { version = "7", default-features = false, features = ["gateways"] }
```

**Server with persistence:**
```toml
pakrr = { version = "7", features = ["lmdb-cache"] }
```
