use cfg_aliases::cfg_aliases;

fn main() {
    // Convenience aliases
    cfg_aliases! {
        wasm_browser: { all(target_family = "wasm", target_os = "unknown") },
        dht: { all(feature = "dht", not(target_family = "wasm")) },
        gateways: { feature = "gateways" },
        client: {
            any(
                all(
                    not(target_family = "wasm"),
                    any(feature = "dht", feature = "gateways")
                ),
                all(
                    target_family = "wasm",
                    feature = "gateways"
                )
            )
        },
    }
}
