# Gateway client addresses and rate limits

The gateway's `http.client_identity` setting determines which client IP is used
for HTTP request limits and user-initiated DHT operation limits. Incoming DHT
traffic continues to use the DHT peer's address.

The default mode, `direct`, uses the TCP peer address and ignores forwarding
headers. Behind a reverse proxy, all visitors share that proxy's IP-based
limits.

## Run as a bootstrap DHT node

A gateway always runs an internal DHT node, but by default that node uses
nostrline's adaptive mode and may stay in client mode when its UDP port is not
reachable from the Internet. To make the gateway itself a bootstrap node, set:

```toml
[nostrline]
port = 6881
public_ip = "203.0.113.10" # optional, recommended for a public node
bootstrap_node = true
```

This starts the DHT node in server mode immediately, so other nodes can use the
gateway's UDP address (`gateway.example.com:6881`) as a bootstrap node. Keep
`nostrline.port` stable and make sure the UDP port is reachable.

The same settings are available as flags or environment variables:
`--bootstrap-node`, `--dht-port`, `--public-ip`, `--bootstrap`, and
`--no-bootstrap` (or `PAKRR_GATEWAY_BOOTSTRAP_NODE`, `PAKRR_GATEWAY_DHT_PORT`,
`PAKRR_GATEWAY_PUBLIC_IP`, `PAKRR_GATEWAY_BOOTSTRAP`, and
`PAKRR_GATEWAY_NO_BOOTSTRAP`). Flags and environment variables override the
configuration file. To run two bootstrap nodes where one connects through the
other, start the first with `PAKRR_GATEWAY_NO_BOOTSTRAP=true`, then start the
second with `PAKRR_GATEWAY_BOOTSTRAP=first.example.com:6881`. See the
[systemd example](../gateway/systemd/pakrr-gateway.service) for an example.

The internal node still uses the configured or default bootstrap list, so it can
join the existing network. To run a bootstrap node for an isolated network, also
set `bootstrap = []`.

## Filter incoming DHT requests

If you embed the gateway in a Rust application, you can set
`DhtConfig::request_filter` through `GatewayBuilder::dht`. When rate limiting
is enabled, the gateway checks this filter first. Only requests the filter
allows count against the peer IP's `dht_quota`.

## Test gateway addresses

`Gateway::run_test` is available by default. It binds HTTP to `127.0.0.1` on
an ephemeral port. Use `gateway.gateway_address()` to get the assigned address.

Enable the `testnet` Cargo feature on `pakrr-gateway` to use the `--testnet`
CLI option or `Gateway::run_testnet`. Both serve HTTP at `127.0.0.1:15411`.

## Configure a trusted proxy

To preserve individual client IPs, configure your proxy to overwrite a header
with the client's IP address. In your gateway configuration file, remove any
existing `client_identity` inline setting from `[http]`. Add this table after
the other `[http]` settings:

```toml
[http.client_identity]
mode = "http_header"
header = "X-Real-IP"
trusted_proxies = ["127.0.0.1/32"]
```

Use the header your proxy overwrites and the immediate proxy's TCP source
address or network. `trusted_proxies` must contain at least one IPv4 or IPv6
CIDR network. An allowed proxy can claim any client IP. Connections from
other peers are closed before HTTP parsing.

Every request must supply exactly one value for the configured header: a bare
IPv4 or IPv6 address without a port. Missing, duplicate, or malformed values
receive `400 Bad Request`, including on the index route, fallback routes,
and CORS preflights. This requirement also applies when rate limiting is
disabled. Address lists such as `X-Forwarded-For` chains are unsupported, and
there is no fallback to other headers or the TCP peer address.

Identity is resolved separately for every request, including requests that
share an HTTP/1 connection or HTTP/2 session. IPv4-mapped IPv6 addresses share
limits with their IPv4 equivalents.

For Cloudflare Tunnel, set `header = "CF-Connecting-IP"` and trust only the
local connector's TCP source address. Health checks must also connect from a
trusted address and supply the configured header in this mode.

Restart the gateway after changing its configuration. See the
[example configuration](../gateway/src/config.example.toml) for all settings.

## Migrate from `behind_proxy`

The `rate_limiter.behind_proxy` setting has been removed. Existing
configurations containing it fail to load rather than silently changing
which client IP is used.

- If it was `false`, remove it to keep using the TCP peer address.
- If it was `true`, remove it and configure `http.client_identity` as shown
  above. Ensure your proxy overwrites the selected header with one client IP.

For Rust callers, remove `behind_proxy` from `RateLimiterConfig` and use
`GatewayBuilder::client_identity` with `ClientIdentityConfig::HttpHeader` to
configure header mode. Omitting the builder setting keeps direct mode.
