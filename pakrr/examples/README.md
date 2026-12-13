# Examples

## Publish 

Publish a SignedPacket for a randomly generated keypair.

```sh
cargo run --example publish [MODE] [GATEWAYS]
```
```
Arguments:
  [MODE]       Publish to DHT only, Gateways only, or default to both [possible values: dht, gateways, both]
  [GATEWAYS]...  List of gateways (only valid if mode is 'gateways')
```

## Resolve

Resolve a SignedPacket for a given public key.

```sh
cargo run --example resolve <PUBLIC_KEY> [MODE] [GATEWAYS]
```
```
Arguments:
  <PUBLIC_KEY>  Pakrr public key (npub encoded) or a URL where the TLD is a Pakrr key
  [MODE]        Resolve from DHT only, Gateways only, or default to both [possible values: dht, gateways, both]
  [GATEWAYS]...   List of gateways (only valid if mode is 'gateways')
```
