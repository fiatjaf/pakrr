# Pakrr Gateway

Pakrr is a fork of [pubky/pkarr](https://github.com/pubky/pkarr), adapted to
secp256k1 (BIP340 x-only) keys and the
[nostrline](https://github.com/fiatjaf/nostrline) DHT (like Mainline, but with secp256k1/Nostr keys).

The `pakrr-gateway` binary is an HTTP gateway and cache for publishing and
resolving Pakrr packets through the nostrline DHT. See
[how Pakrr gateways work](../design/gateways.md).

## Installation

```bash
cargo install pakrr-gateway
```

From a source checkout, inspect all CLI options with:

```bash
cargo run -p pakrr-gateway -- --help
```

## Running the Gateway

Run with defaults:

```bash
pakrr-gateway
```

By default, the HTTP server binds to `0.0.0.0:8080`, which exposes it on all
IPv4 interfaces. It is available locally at `http://localhost:8080`, but it may
also be reachable from the LAN or Internet. Apply appropriate firewall or
reverse-proxy access controls on network-reachable hosts. The configuration
file can change the port.

Copy and edit the bundled
[example configuration](./src/config.example.toml), then pass its path:

```bash
pakrr-gateway --config ./config.toml
```

Without `cache.path`, the gateway creates a new cache in a temporary directory on
each run. Configure a stable path if the cache should survive restarts. The
example file also documents DHT, TTL, and rate-limit settings. For client IP
configuration behind a reverse proxy or Cloudflare Tunnel, see
[gateway deployment](../docs/gateway-deployment.md).

Configure logging with a tracing filter:

```bash
pakrr-gateway --tracing-env-filter pakrr_gateway=debug,tower_http=debug
```
