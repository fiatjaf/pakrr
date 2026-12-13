# Pakrr basic spec

This document specifies the minimum required features for interoperability between Pakrr implementations.

## TLD

Pakrr uses [NIP-19 `npub`](https://github.com/nostr-protocol/nips/blob/master/19.md) encoding to turn the 32 bytes of secp256k1 x-only public keys into Top-level domains compatible with DNS and URIs. An `npub` is exactly 63 characters, the maximum length of a DNS label.

While a TLD should work with any URI scheme, sometimes printing the encoded public-key alone is lacking context, so it is advisable to add `pk:`;
```
pk:npub1wmn7kc3qjll83v39ww3qfa2tmfduxz4826kxap6pqw878wc4dffq6efkuq
```

Implementations should be able to parse both `pk:<npub>` and standalone `<npub>`, and preferably any 63 character TLD in any valid URI. z-base32 public keys may still be accepted for backward compatibility.


## SignedPacket

### Encoding

The canonical serialization then for Signed Pakrr packet is as follows:

```abnf
SignedPacket = public-key signature timestamp dns-packet

public-key  = 32 OCTET ; secp256k1 x-only public key
signature   = 64 OCTET ; BIP340 Schnorr signature over the timestamp and encoded DNS packet
timestamp   =  8 OCTET ; big-endian UNIX timestamp in microseconds
dns-packet  =  * OCTET ; compressed encoded DNS answer packet, less than 1000 bytes
```

### DNS packet

All resource records in the packet should be relative to the TLD (public key) that signs the packet, for example:
```
foo 300 A 104.21.59.30
```
should be converted to
```
foo.npub1wmn7kc3qjll83v39ww3qfa2tmfduxz4826kxap6pqw878wc4dffq6efkuq 300 A 104.21.59.30
```

Because the TLD in Pakrr is so long, packets should be [compressed](https://datatracker.ietf.org/doc/html/rfc1035#section-4.1.4) when encoded. But implementations should however be able to parse uncompressed packets.

### Signing

Signing follows the [bep_0044](https://www.bittorrent.org/beps/bep_0044.html) specification for signing Mutable Items, enabling SignedPackets to be published on the Mainline DHT.

The signable timestamp and dns packet is bencoded as follows:

```abnf
signable          = prefix dns-packet

prefix            = "3:seqi" timestamp "e1:v" dns-packet-length ":"
dns-packet        = * OCTET ; compressed encoded DNS answer packet, less than 1000 bytes

timestamp         = 1*DIGIT ; Integer representing the timestamp
dns-packet-length = 1*DIGIT ; Integer representing the length of the encoded DNS packet
```

### Verification

Implementations should verify the following upon receiving a candidate signed packet for public key:

1. Timestamp is more recent than what they already have in cache
2. Signature over the signable bencoded timestamp and dns packet, is valid for the public key
3. DNS packet can be parsed correctly

## Publishing and resolving

Signed packets are published and resolved through [Mainline Dht](https://www.bittorrent.org/beps/bep_0005.html), using the extension to store [mutable arbitrary data](https://www.bittorrent.org/beps/bep_0044.html).

To publish a signed packet, it should be converted to a DHT `put message` arguments:

| DHT message field | Signed packet field |
| ----------------- | ------------------- |
| k                 | public_key bytes    |
| seq               | timestamp           |
| sig               | signature           |
| v                 | encoded dns packet  |

The `salt` field is ignored.

To lookups a `public_key`, DHT `get message` on the `sha1` hash of the public_key (ignoring `salt`), and optionally using the `timestamp` of the most recent known signed packet for that public_key, as a `seq` argument:

| DHT message argument | Signed packet field |
| -------------------- | ------------------- |
| target               | sha1(public_key)    |
| seq                  | timestamp           |
