#[cfg(gateways)]
use crate::gateway_client::GatewayError;

/// Errors that can occur while building a [`super::Client`].
#[derive(thiserror::Error, Debug)]
pub enum BuildError {
    /// Client configured without DHT client or gateways.
    #[error("client configured without DHT client or gateways")]
    NoNetwork,

    #[cfg(dht)]
    /// Failed to build the DHT client.
    #[error("failed to build the DHT client: {0}")]
    DhtBuildError(std::io::Error),

    #[cfg(gateways)]
    /// Passed an empty list of gateways.
    #[error("passed an empty list of gateways")]
    EmptyListOfGateways,

    #[cfg(gateways)]
    /// Failed to build the gateway backend.
    #[error("failed to build the gateways client: {0}")]
    GatewayBuildError(GatewayError),
}

/// Errors that can occur while publishing a [`crate::SignedPacket`].
#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq, Hash)]
pub enum PublishError {
    /// DHT publish had no candidate nodes to query.
    #[error("DHT publish queried no nodes")]
    NoDhtNodesQueried,

    /// No DHT node or gateway produced a response for the publish query.
    #[error("publish query received no responses")]
    NoResponses,

    /// DHT publish query was rejected with an explicit error response.
    #[error("DHT publish query was rejected with code: {code}, description: {description}")]
    Rejected {
        /// Error response code.
        code: i32,
        /// Error response description.
        description: String,
    },

    /// Found a more recent [`crate::SignedPacket`].
    #[error("found a more recent SignedPacket")]
    NotMostRecent,

    /// All responses were unexpected.
    #[error("all responses were unexpected")]
    UnexpectedResponses,
}

/// Errors that can occur while resolving a [`crate::SignedPacket`].
#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq, Hash)]
pub enum ResolveError {
    /// DHT resolve queried no nodes.
    #[error("DHT resolve queried no nodes")]
    NoDhtNodesQueried,

    /// No DHT node or gateway produced a response for the resolve query.
    #[error("resolve query received no responses")]
    NoResponses,

    /// The resolve query received responses, but none were usable.
    #[error("resolve query received no usable responses")]
    NoUsableResponses,

    /// No [`crate::SignedPacket`] was found for the requested [`crate::PublicKey`].
    #[error("SignedPacket was not found")]
    NotFound,

    /// The network found a newer mutable item that is not a valid signed packet.
    #[error("mutable item at seq {seq} is not a valid signed packet")]
    InvalidSignedPacket {
        /// Mutable item sequence number.
        seq: i64,
    },

    /// All responses were unexpected.
    #[error("all responses were unexpected")]
    UnexpectedResponses,
}

#[cfg(dht)]
impl From<crate::dht::PublishError> for PublishError {
    fn from(value: crate::dht::PublishError) -> Self {
        match value {
            crate::dht::PublishError::Timeout => PublishError::NoResponses,
            crate::dht::PublishError::NoClosestNodes => PublishError::NoDhtNodesQueried,
            crate::dht::PublishError::ErrorResponse { code, description } => {
                PublishError::Rejected { code, description }
            }
            crate::dht::PublishError::NotMostRecent => PublishError::NotMostRecent,
            crate::dht::PublishError::Other(_) => PublishError::UnexpectedResponses,
        }
    }
}

#[cfg(gateways)]
impl From<GatewayError> for PublishError {
    fn from(value: GatewayError) -> Self {
        match value {
            GatewayError::Timeout | GatewayError::Request(_) | GatewayError::DhtUnavailable => {
                PublishError::NoResponses
            }
            GatewayError::NotMostRecent => PublishError::NotMostRecent,
            _ => PublishError::UnexpectedResponses,
        }
    }
}

#[cfg(dht)]
impl From<crate::dht::ResolveError> for ResolveError {
    fn from(value: crate::dht::ResolveError) -> Self {
        match value {
            crate::dht::ResolveError::NoNodesQueried => ResolveError::NoDhtNodesQueried,
            crate::dht::ResolveError::NoNodesResponded => ResolveError::NoResponses,
            crate::dht::ResolveError::NoUsableResponses => ResolveError::NoUsableResponses,
            crate::dht::ResolveError::InvalidSignedPacket { seq } => {
                ResolveError::InvalidSignedPacket { seq }
            }
            crate::dht::ResolveError::NotFound => ResolveError::NotFound,
        }
    }
}

#[cfg(gateways)]
impl From<GatewayError> for ResolveError {
    fn from(value: GatewayError) -> Self {
        match value {
            GatewayError::Timeout | GatewayError::Request(_) | GatewayError::DhtUnavailable => {
                ResolveError::NoResponses
            }
            GatewayError::NotFound => ResolveError::NotFound,
            GatewayError::InvalidSignedPacketSeq { seq } => ResolveError::InvalidSignedPacket { seq },
            _ => ResolveError::UnexpectedResponses,
        }
    }
}

#[cfg(all(test, gateways))]
mod gateway_tests {
    use super::*;
    use crate::gateway_client::GatewayError;

    fn gateway_request_error() -> GatewayError {
        let error = reqwest::Client::new().get("://").build().unwrap_err();
        GatewayError::Request(error)
    }

    #[test]
    fn dht_gateway_errors_map_to_publish_errors() {
        assert!(matches!(
            PublishError::from(GatewayError::DhtUnavailable),
            PublishError::NoResponses
        ));
    }

    #[test]
    fn dht_gateway_errors_map_to_resolve_errors() {
        assert!(matches!(
            ResolveError::from(GatewayError::DhtUnavailable),
            ResolveError::NoResponses
        ));
    }

    #[test]
    fn gateway_timeouts_map_to_operation_specific_errors() {
        assert_eq!(
            PublishError::from(GatewayError::Timeout),
            PublishError::NoResponses
        );
        assert_eq!(
            ResolveError::from(GatewayError::Timeout),
            ResolveError::NoResponses
        );
    }

    #[test]
    fn gateway_request_failures_map_to_no_response_errors() {
        assert_eq!(
            PublishError::from(gateway_request_error()),
            PublishError::NoResponses
        );
        assert_eq!(
            ResolveError::from(gateway_request_error()),
            ResolveError::NoResponses
        );
    }

    #[test]
    fn gateway_bad_request_is_an_unexpected_resolve_response() {
        assert_eq!(
            ResolveError::from(GatewayError::BadRequest),
            ResolveError::UnexpectedResponses
        );
    }

    #[test]
    fn gateway_bad_request_is_an_unexpected_publish_response() {
        assert_eq!(
            PublishError::from(GatewayError::BadRequest),
            PublishError::UnexpectedResponses
        );
    }
}

#[cfg(all(test, dht))]
mod dht_tests {
    use super::*;

    #[test]
    fn dht_publish_without_closest_nodes_maps_to_no_dht_nodes_queried() {
        assert_eq!(
            PublishError::from(crate::dht::PublishError::NoClosestNodes),
            PublishError::NoDhtNodesQueried
        );
    }

    #[test]
    fn dht_resolve_without_responses_is_not_a_generic_query_timeout() {
        assert_eq!(
            ResolveError::from(crate::dht::ResolveError::NoNodesResponded),
            ResolveError::NoResponses
        );
    }

    #[test]
    fn dht_resolve_without_usable_responses_is_preserved() {
        assert_eq!(
            ResolveError::from(crate::dht::ResolveError::NoUsableResponses),
            ResolveError::NoUsableResponses
        );
    }
}
