# JS Pakrr bindings

Pakrr is a fork of [pubky/pkarr](https://github.com/pubky/pkarr), adapted to
secp256k1 (BIP340 x-only) keys and the
[nostrline](https://github.com/fiatjaf/nostrline) DHT (like Mainline, but with secp256k1/Nostr keys).

Wasm-pack wrap of the [Pakrr](https://github.com/fiatjaf/pakrr) client.

## How To Build/Test the NPM Package

1. Create a binary to run a testnet nostrline DHT and Pakrr gateway. Go to the root
   folder and run `cargo build -p pakrr-gateway --features testnet`
2. Go to `bindings/js/pkg`
3. Run `npm run build`
5. Run tests with `npm run test`
6. EXTRA: If you want to run example, `npm run example`
