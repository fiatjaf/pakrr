# Introduction to Pakrr

> Public-Key Addressable Resource Records

Pakrr is a system that turns secp256k1 (BIP340 x-only) public keys into sovereign, censorship-resistant
top-level domains. By publishing DNS records to nostrline, a DHT modeled on
BitTorrent Mainline but using secp256k1/Nostr keys, Pakrr enables anyone with a
private key to own their online identity without relying on registrars,
platforms, or centralized authorities.

Pakrr is a fork of [pubky/pkarr](https://github.com/pubky/pkarr), adapted to
secp256k1 (BIP340 x-only) keys and the
[nostrline](https://github.com/fiatjaf/nostrline) DHT (like Mainline, but with
secp256k1/Nostr keys).

## The Problem

The current internet has a fundamental ownership problem. Despite the promise of
the web as a decentralized medium, most online identities depend on centralized
gatekeepers.

### Domain Names Require Permission

Traditional DNS is hierarchical. To own a domain, you need a registrar. That
registrar operates under the authority of ICANN and various governments. Your
domain can be seized, suspended, or transferred without your consent. History
is full of examples: political dissidents losing their domains, businesses
disrupted by registrar disputes, and entire country-code TLDs becoming
unreliable due to geopolitical conflicts.

### Platforms Own Your Identity

When you create an account on a social platform, you are borrowing an identity.
Your username, your follower graph, your content, and your reputation all live
on servers you do not control. Deplatforming is not a hypothetical risk; it
happens routinely. When it does, you lose everything: your audience, your
history, and often your ability to redirect people to where you went next.

### Links Break When Services Disappear

Every URL that points to a centralized service is a promise that service will
keep. When platforms shut down, pivot, or simply change their URL structure,
those links die. The web accumulates link rot at an alarming rate, eroding the
connective tissue of human knowledge.

### Users Never Truly Own Anything

The combination of these factors means that most users have no real sovereignty
online. You cannot take your identity with you. You cannot guarantee your
content remains accessible. You are always renting, never owning.

## The Solution

Pakrr addresses these problems by making public keys function as domain names
and using a distributed network for discovery.

### Public Keys as Domains

In Pakrr, your identity is a secp256k1 (BIP340 x-only) public key. This key becomes your
top-level domain, no registrar required. Because you generated the key yourself
and you alone hold the private key, no one can take it from you. Your identity
is cryptographic, not bureaucratic.

A Pakrr public key looks like this:

```
npub1wmn7kc3qjll83v39ww3qfa2tmfduxz4826kxap6pqw878wc4dffq6efkuq
```

This 63-character string is a NIP-19 `npub` encoding of a secp256k1 public
key. It can function as a TLD in URIs, allowing URLs like:

```
https://npub1wmn7kc3qjll83v39ww3qfa2tmfduxz4826kxap6pqw878wc4dffq6efkuq
```

### nostrline DHT for Discovery

Pakrr stores DNS records on nostrline, a distributed hash table that follows the
design of the one powering trackerless BitTorrent. It uses the same Kademlia
routing and BEP 5 message format, but runs as its own network with
secp256k1/Nostr keys for identities and signatures. Because it is a separate
DHT, Pakrr records do not share routing space with BitTorrent Mainline.

### Standard DNS Records, Self-Signed

Pakrr packets contain ordinary DNS resource records: A records, AAAA records,
TXT records, CNAME records, and so on. The difference is that you sign these
records yourself with your private key. Anyone who retrieves your records can
verify the signature against your public key, ensuring authenticity without
trusting any intermediary.

### Change Providers Without Losing Identity

Because you control your DNS records, you can point them anywhere. If a hosting
provider becomes unreliable, you update your records to point elsewhere. If a
platform bans you, you redirect your identity to a new home. Your public key
remains constant; only the records change.

## Key Concepts

### SignedPacket

The fundamental data unit in Pakrr is the SignedPacket. It contains everything
needed to verify and use a set of DNS records:

| Component | Size | Description |
|-----------|------|-------------|
| Public Key | 32 bytes | secp256k1 x-only public key identifying the owner |
| Signature | 64 bytes | Nostr event signature proving authenticity |
| Timestamp | 8 bytes | Microsecond UNIX timestamp for versioning |
| DNS Packet | Up to 1000 bytes | Compressed DNS resource records |

The timestamp ensures that newer records supersede older ones. The signature is
a BIP340 signature over a NIP-01 Nostr event (kind `20007`, no tags) whose
`created_at` is the timestamp in seconds and whose `content` is the
base64-encoded DNS packet. That covers both the timestamp and the packet, preventing tampering.
The 1000-byte limit on the DNS packet is a constraint of the nostrline DHT.

### PublicKey Encoding

Pakrr uses NIP-19 `npub` encoding to represent public keys as human-typeable
strings. The encoding produces 63-character strings using only lowercase
letters and digits, making them suitable for use in domain names and URIs.
z-base32 encodings are still accepted when parsing.

### Ephemeral Storage and Republishing

The nostrline DHT does not store data permanently. Records are dropped after
hours or days if not refreshed. This is a feature, not a bug: it prevents the
network from accumulating stale data indefinitely.

However, it means that active records must be republished periodically. This
can be done by:

- The user themselves, running a client that republishes automatically
- Friends or associates who care about keeping the records alive
- Hosting providers mentioned in the records, who are incentivized to keep
  their customers discoverable

### Gateways

Gateways are HTTP gateways to the DHT.

**Browser access**: Web browsers cannot directly participate in the DHT.
   Gateways provide an HTTP API that browser-based applications can use.

Gateways also serve as caching layers, reducing DHT traffic and improving
response times for frequently-accessed records.

## Why Not Alternatives?

### Blockchain-Based Domain Systems

Systems like ENS (Ethereum Name Service) or Handshake offer human-readable
names on blockchains. However, they introduce significant drawbacks:

- **Cost**: Registering and updating records requires transaction fees
- **Speed**: Blockchain confirmations take time
- **Chain lock-in**: Your identity becomes tied to a specific blockchain's
  fortunes
- **Artificial scarcity**: Human-readable names create speculation and
  rent-seeking behavior around desirable names

Pakrr avoids all of these by using keys directly. There is no scarcity in
public keys, no fees to update records, and no dependency on any specific
chain.

### GNU Name System

GNS is a sophisticated system with native support for petnames and complex
identity delegation. However, it requires adopting the entire GNU net stack
and has seen limited adoption. It also requires more storage and bandwidth
from its DHT than the 1000-byte limit that nostrline enforces.

Pakrr takes a minimalist approach: leverage existing infrastructure and leave
petname systems to the application layer.

### Ad-Hoc Protocol Solutions

Many open social protocols attempt to solve discovery within their own network
of participants. This approach has problems:

- Service providers may resist, preferring to keep users locked in
- The protocol infrastructure must become a gossip network
- Achieving consistency effectively means reinventing a DHT
- Each protocol reinvents the wheel independently

Pakrr provides a shared discovery layer that any protocol can use, avoiding
fragmentation.

## The Trade-offs

Pakrr makes explicit trade-offs in pursuit of simplicity and sovereignty.

### 1000-Byte Packet Limit

The nostrline DHT limits mutable data to 1000 bytes. This is enough for several
DNS records but not for storing large amounts of data. Pakrr is a discovery
layer, not a storage platform. Use your records to point to where your data
actually lives.

### Ephemeral Records

Records must be republished periodically or they disappear. This requires
either running your own republishing client or relying on others to republish
for you. For most users, hosting providers and gateways handle this automatically.

### No Human-Readable Names

Public keys are not memorable. You cannot tell someone your Pakrr address over
the phone. This is the price of true sovereignty: names that humans find
convenient require some form of registry, and registries introduce
centralization.

However, you can build human-readable naming on top of Pakrr. A petname system,
a personal phonebook, or even a traditional DNS record that points to a Pakrr
key can all provide human-friendly interfaces while preserving the underlying
sovereignty.

### DHT Latency

Traversing the DHT can take several seconds on a cache miss. Pakrr mitigates
this through aggressive caching at multiple layers: clients cache locally,
gateways cache for their users, and frequently-accessed records stay warm in
the DHT itself.

## Philosophy

### Sovereignty First

The core principle of Pakrr is that users should control their own identity.
No registrar, no platform, no government should be able to revoke your ability
to be found online. Cryptographic keys make this possible.

### Build on Existing Infrastructure

Rather than inventing a new discovery protocol, Pakrr builds on the proven
Kademlia design of BitTorrent Mainline. nostrline is a separate network with
secp256k1/Nostr keys, so Pakrr gets a battle-tested DHT model without competing
with BitTorrent's routing space.

### Minimalism Over Features

Pakrr does one thing: map public keys to DNS records via the DHT. It does not
try to solve human-readable naming, data storage, social graphs, or identity
semantics. Each of those problems can be solved in layers above Pakrr, using
Pakrr as the foundation.

### Interoperability Through Standards

By using standard DNS records, Pakrr can integrate with existing systems. A
DNS resolver that understands Pakrr can serve records to any application that
speaks DNS. This means Pakrr can work with existing software, not just
purpose-built clients.

## Getting Started

To explore Pakrr:

- Resolve records from a public gateway, such as `https://pakrr.njump.me/<npub>` or
  `https://pakrr.fiatjaf.com/<npub>`
- Read the [specification](../design/base.md) for implementation details
- Check the [examples](../pakrr/examples/README.md) for code samples
- Run the [`pakrr-gateway` binary](../gateway/README.md) to support UDP-restricted
  clients

Pakrr gives you a permanent, portable, sovereign identity. What you build on
top of it is up to you.
