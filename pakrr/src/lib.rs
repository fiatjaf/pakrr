#![doc = include_str!("../README.md")]
//! ## Feature flags
#![cfg_attr(doc, doc = document_features::document_features!())]
//!

#![cfg_attr(not(test), warn(unused_crate_dependencies))]
#![deny(missing_docs)]
#![deny(rustdoc::broken_intra_doc_links)]
#![cfg_attr(not(test), deny(clippy::unwrap_used))]

// Used only by rustdoc to generate the feature list above.
#[cfg(not(doc))]
use document_features as _;

// Modules
#[cfg(client)]
mod client;
#[cfg(dht)]
pub mod dht;
#[cfg(client)]
pub mod extra;
#[cfg(gateways)]
pub mod gateway_client;
pub mod types;

/// Default minimum TTL: 5 minutes.
pub const DEFAULT_MINIMUM_TTL: u32 = 300;
/// Default maximum TTL: 24 hours.
pub const DEFAULT_MAXIMUM_TTL: u32 = 24 * 60 * 60;
/// Default [Gateways](https://github.com/fiatjaf/pakrr/blob/main/design/gateways.md).
pub const DEFAULT_GATEWAYS: [&str; 2] = ["https://pakrr.njump.me", "https://pakrr.fiatjaf.com"];
/// Gateway response header carrying the mutable item sequence number when the
/// DHT has a newer mutable item that is not a valid signed packet for a key.
pub const PAKRR_INVALID_SIGNED_PACKET_SEQ: &str = "Pakrr-Invalid-Signed-Packet-Seq";
/// Gateway response header carrying the number of DHT nodes that acknowledged
/// storing a published packet.
pub const PAKRR_DHT_STORED_NODES: &str = "Pakrr-Dht-Stored-Nodes";
#[cfg(feature = "__client")]
/// Default cache size: 1000
pub const DEFAULT_CACHE_SIZE: usize = 1000;

// Exports
#[cfg(client)]
#[allow(deprecated)]
pub use client::builder::DEFAULT_REQUEST_TIMEOUT;
#[cfg(client)]
pub use client::cache::{Cache, CacheKey, InMemoryCache};
#[cfg(client)]
pub use client::{
    builder::{DEFAULT_DHT_REQUEST_TIMEOUT, DEFAULT_GATEWAY_REQUEST_TIMEOUT},
    Client, ClientBuilder,
};
pub use types::*;

// Rexports
#[cfg(feature = "signed_packet")]
pub use simple_dns as dns;

pub mod errors {
    //! Exported errors

    pub use super::types::errors::*;

    #[cfg(gateways)]
    pub use super::client::InvalidGatewayUrl;
    #[cfg(client)]
    pub use super::client::{BuildError, PublishError, ResolveError};
}
