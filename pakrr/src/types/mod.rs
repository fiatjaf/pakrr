//! Protocol data types.

mod keys;
mod resolve_policy;
#[cfg(feature = "signed_packet")]
pub(crate) mod signed_packet;
#[cfg(feature = "signed_packet")]
mod timestamp;

pub use keys::{Keypair, PublicKey, SecretKey};
pub use resolve_policy::ResolvePolicy;
#[cfg(feature = "signed_packet")]
pub use signed_packet::{SignedPacket, SignedPacketBuilder, SIGNED_PACKET_EVENT_KIND};
#[cfg(feature = "signed_packet")]
pub use timestamp::Timestamp;

/// Documentation alias for the number of DHT nodes that acknowledged storing a
/// published packet.
pub type StoredNodeCount = u32;

/// Exported type errors.
pub mod errors {
    pub use super::keys::{PublicKeyError, SecretKeyError};

    #[cfg(feature = "signed_packet")]
    pub use super::signed_packet::{SignedPacketBuildError, SignedPacketVerifyError};
}
