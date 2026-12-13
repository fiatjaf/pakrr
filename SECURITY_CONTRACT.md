# Security contract

Pakrr maps secp256k1 (BIP340 x-only) identities to signed DNS records. The Rust library publishes
and resolves them; the gateway bridges HTTP and DHT; JS/WASM bindings use gateways.
Pubky uses this to discover homeservers. Keys control publication and may
authenticate services; failures can misdirect connections or deny discovery.

Owner: [@andrei-21](https://github.com/andrei-21). Reviewed: 2026-11-13.
Implementation baseline: `0322f88`. These are intended guarantees under the
conditions below, not a completed audit.

## From a key to a trusted connection

Peers, gateways, and publishers may be hostile. Network resolution must verify
that records belong to the requested key. This establishes the signer's
authority over those records, not the safety of their contents or destinations.
Applications choose trusted identities and enforce authorization and
destination restrictions; Pakrr does not make those decisions.

Verification uses `k256` (BIP340 Schnorr), secure key generation, a secp256k1 `dht` implementation for DHT
authentication, and `simple-dns` parsing. Packets are signed through a NIP-01 Nostr event (kind `20007`) that binds the
public key, packet timestamp at whole-second precision, and compressed DNS packet; the DHT item reconstructs that
event for verification. Callers protect signing keys.
Once records enter a [cache](pakrr/src/client/cache.rs), the client trusts
their validity and key association. Cache implementations and storage therefore
form part of the security boundary, alongside process and OS integrity.

Discovery can delegate to another identity. Native TLS verification based on
Pakrr identity keys is not available in the secp256k1 build, because TLS has no
BIP340 Schnorr signature scheme. Applications must handle endpoint changes and
failures, and rely on conventional HTTPS and its certificate trust model. See
[supported configurations](docs/integration.md).

## Authenticity does not establish freshness or availability

The signer chooses the timestamp, including past or future values; a signature
does not prove publication time. Cache freshness also depends on local time and
unsigned observation metadata that gateways can misreport. Choosing a
[resolution policy](pakrr/src/types/resolve_policy.rs) is the caller's choice:
valid results can be stale, and concurrent lookups need not return in order.
Shared-cache writers must meet the
[coordination requirements](pakrr/src/client/builder.rs).

Records are public, with no confidentiality, global freshness, durable storage,
or availability guarantee. Publishers must republish; consumers must tolerate
withheld records and outages. Gateway limits constrain hostile requests but cannot
prevent every denial of service. Operators own capacity, host and transport
protection, including the [proxy trust boundary](gateway/src/rate_limiting.rs).

## Evidence and maintenance

The linked API docs define detailed obligations. Dependency correctness and
environment integrity are assumptions; [locked versions](Cargo.lock) and
[regression tests](pakrr/src/client/tests.rs) provide context and evidence only
for the versions and cases tested. No independent security audit is cited.

Report vulnerabilities via [GitHub](https://github.com/fiatjaf/pakrr/security).
The owner updates this contract and API docs when guarantees, assumptions,
obligations, or supported configurations change.
