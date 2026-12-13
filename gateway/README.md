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
example file also documents DHT, TTL, and rate-limit settings. Set
`[nostrline] bootstrap_node = true` to run the gateway's internal DHT node in
server mode and use it as a bootstrap node. For client IP configuration behind
a reverse proxy or Cloudflare Tunnel, see
[gateway deployment](../docs/gateway-deployment.md).

Configure logging with a tracing filter:

```bash
pakrr-gateway --tracing-env-filter pakrr_gateway=debug,tower_http=debug
```

## Flags and environment variables

Runtime settings can be supplied as flags or environment variables. They
override values loaded from the configuration file.

| Flag | Environment variable |
| --- | --- |
| `--config` | `PAKRR_GATEWAY_CONFIG` |
| `--http-port` | `PAKRR_GATEWAY_HTTP_PORT` |
| `--http-max-connections` | `PAKRR_GATEWAY_HTTP_MAX_CONNECTIONS` |
| `--http-max-connection-age-seconds` | `PAKRR_GATEWAY_HTTP_MAX_CONNECTION_AGE_SECONDS` |
| `--dht-port` | `PAKRR_GATEWAY_DHT_PORT` |
| `--public-ip` | `PAKRR_GATEWAY_PUBLIC_IP` |
| `--bootstrap-node` | `PAKRR_GATEWAY_BOOTSTRAP_NODE` |
| `--bootstrap` | `PAKRR_GATEWAY_BOOTSTRAP` |
| `--no-bootstrap` | `PAKRR_GATEWAY_NO_BOOTSTRAP` |
| `--request-timeout-seconds` | `PAKRR_GATEWAY_REQUEST_TIMEOUT_SECONDS` |
| `--cache-path` | `PAKRR_GATEWAY_CACHE_PATH` |
| `--cache-size` | `PAKRR_GATEWAY_CACHE_SIZE` |
| `--minimum-ttl` | `PAKRR_GATEWAY_MINIMUM_TTL` |
| `--maximum-ttl` | `PAKRR_GATEWAY_MAXIMUM_TTL` |
| `--no-rate-limiter` | `PAKRR_GATEWAY_NO_RATE_LIMITER` |

`--bootstrap` and `PAKRR_GATEWAY_BOOTSTRAP` replace the default bootstrap list
with a comma-separated list of `host:port` addresses. Use `--no-bootstrap` (or
`PAKRR_GATEWAY_NO_BOOTSTRAP=true`) for an isolated network. `--bootstrap-node`
starts the internal DHT node in server mode so other nodes can bootstrap from
it.

Settings not listed above, such as reverse-proxy client identity and individual
rate-limit quotas, remain configuration-file only.

For example, a first bootstrap node in an isolated network:

```bash
PAKRR_GATEWAY_BOOTSTRAP_NODE=true \
PAKRR_GATEWAY_NO_BOOTSTRAP=true \
PAKRR_GATEWAY_DHT_PORT=6881 \
pakrr-gateway
```

A second bootstrap node connecting through the first one:

```bash
PAKRR_GATEWAY_BOOTSTRAP_NODE=true \
PAKRR_GATEWAY_BOOTSTRAP=node-a.example.com:6881 \
PAKRR_GATEWAY_DHT_PORT=6882 \
PAKRR_GATEWAY_HTTP_PORT=8081 \
pakrr-gateway
```

## systemd

An example unit is provided at
[`systemd/pakrr-gateway.service`](./systemd/pakrr-gateway.service). It declares
the gateway settings directly with `Environment=` lines. Install and start it
with:

```bash
sudo install -m 644 systemd/pakrr-gateway.service /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now pakrr-gateway
```

The unit runs as a dynamic unprivileged user and stores its cache in
`/var/lib/pakrr-gateway`. To run a second bootstrap node, copy the unit to
another name such as `pakrr-gateway-node-b.service`, then change its
`Description`, ports, and bootstrap settings.

