# Pakrr

Pakrr is a fork of [pubky/pkarr](https://github.com/pubky/pkarr), adapted to
secp256k1 (BIP340 x-only) keys and the
[masterline](https://github.com/fiatjaf/masterline) DHT (a fork of mainline).

Public-Key Addressable Resource Records for publishing and resolving DNS packets over [masterline DHT](https://github.com/fiatjaf/masterline)

### 📦 Installation

This package is generated via `wasm-pack` and includes TypeScript definitions.

```bash
npm install @synonymdev/pakrr
```

### 🚀 Quick Start

```javascript
const { Client, Keypair, ResolvePolicy, SignedPacket } = require('@synonymdev/pakrr');

// Create a new keypair and client
const keypair = new Keypair();
const client = new Client();

// Build a DNS packet
const builder = SignedPacket.builder();
builder.addTxtRecord("_service", "pakrr=v1.0", 3600);
builder.addARecord("www", "192.168.1.1", 3600);

// Sign and publish
const packet = builder.buildAndSign(keypair);
const storedNodeCount = await client.publish(packet);
console.log(`Stored on at least ${storedNodeCount} DHT nodes`);

// Resolve later
const resolved = await client.resolve(
    keypair.publicKey(),
    ResolvePolicy.CacheFirst,
);
console.log('Records:', resolved?.records ?? 'No packet found');
```

### 🏗️ API Overview

#### Core Classes

- **`Client`** - Publish and resolve packets via Pubky gateways
- **`ResolvePolicy`** - Select cache-only, cache-first, or network-only resolution
- **`Keypair`** - Generate and manage secp256k1 keypairs
- **`SignedPacket`** - Build and sign DNS packets
- **`Utils`** - Utility functions for validation

#### Client Methods

```javascript
const { Client, ResolvePolicy } = require('@synonymdev/pakrr');

const client = new Client(); // Default gateways and 30s timeout
const customClient = new Client(gateways, timeoutMs);   // Custom configuration

const storedNodeCount = await client.publish(packet); // Minimum known DHT node count
const cached = await client.resolve(publicKey, ResolvePolicy.CacheOnly);
const fresh = await client.resolve(publicKey, ResolvePolicy.CacheFirst);
const latest = await client.resolve(publicKey, ResolvePolicy.NetworkOnly);

const gateways = Client.defaultGateways();          // Get default gateway list
```

#### Keypair Operations

```javascript
const { Keypair } = require('@synonymdev/pakrr');

const keypair = new Keypair();                    // Generate new keypair
const restored = Keypair.fromSecretKey(bytes);    // Restore from an existing secret

const publicKey = keypair.publicKey();            // z-base-32 public key
const publicBytes = keypair.publicKeyBytes();     // Raw public key bytes
const secretBytes = keypair.secretKeyBytes();     // Raw secret key bytes
```

#### Packet Building

```javascript
const { SignedPacket } = require('@synonymdev/pakrr');

const builder = SignedPacket.builder();

// Add DNS records (all 7 supported types)
builder.addTxtRecord(name, value, ttl);         // TXT records
builder.addARecord(name, ipv4, ttl);            // IPv4 addresses
builder.addAAAARecord(name, ipv6, ttl);         // IPv6 addresses
builder.addCnameRecord(name, target, ttl);      // Canonical names
builder.addNsRecord(name, nameserver, ttl);     // Name server records

// SVCB/HTTPS Parameters
const params = {
    port: 443,                           // Port number
    ipv4hint: "192.0.2.1",              // IPv4 hints (string or array)
    ipv6hint: ["2001:db8::1"],          // IPv6 hints (string or array)
    alpn: ["h2", "http/1.1"],           // ALPN protocol IDs
};

builder.addHttpsRecord(name, priority, target, ttl, params);  // HTTPS service records
builder.addSvcbRecord(name, priority, target, ttl, params);   // Service binding records

// Optional: Set custom timestamp
builder.setTimestamp(Date.now());

// Build and sign
const packet = builder.buildAndSign(keypair);

// Access packet data
console.log(packet.publicKey);
console.log(packet.timestampMs);
console.log(packet.records);
```

`resolve` returns `null` when no packet is found. Other resolution failures reject with
JavaScript `Error` objects carrying a stable `code`, such as `NoResponses`,
`NoUsableResponses`, or `InvalidSignedPacket`.

### 🧪 Examples

Run the example to see Pakrr in action:

```bash
npm run example          # Basic publish/resolve workflow
```

### 🌐 Network Operations

The client by **default** uses the following gateways:
- `https://pakrr.pubky.app`
- `https://pakrr.pubky.org`

#### Custom Configuration

To publish the records to a custom gateway, compile the `pakrr-gateway` binary from source. Navigate to the pakrr [repository](https://github.com/fiatjaf/pakrr) and:

```bash
cargo build -p pakrr-gateway --features testnet
./target/debug/pakrr-gateway --testnet
```

After configuring your custom gateway, you can initialize a client with custom gateway URLs:

```javascript
const { Client } = require('@synonymdev/pakrr');

const customGateways = ['http://localhost:15411'];
const client = new Client(customGateways, 10000); // 10s timeout
```

### 🧪 Testing and Examples

To run tests and examples:

```bash
# Run tests. NOTE: Integration tests require a local pakrr-gateway server (see Custom Configuration above)
cd pkg
npm run test

# Run examples
npm run example
```

### 📄 License

MIT License - see LICENSE file for details.
