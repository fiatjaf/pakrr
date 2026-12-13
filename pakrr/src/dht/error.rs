use nostrline::errors::PutMutableError;

/// DHT publish error.
#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq, Hash)]
pub enum PublishError {
    /// DHT query timed out.
    #[error("DHT query timed out")]
    Timeout,

    /// DHT query found no closest nodes.
    #[error("DHT query found no closest nodes")]
    NoClosestNodes,

    /// DHT query returned an error response.
    #[error("DHT query returned error response code: {code}, description: {description}")]
    ErrorResponse {
        /// Error response code.
        code: i32,
        /// Error response description.
        description: String,
    },

    /// Packet is not the most recent.
    #[error("packet is not the most recent")]
    NotMostRecent,

    /// DHT publish failed for an unclassified reason.
    #[error("DHT publish failed: {0}")]
    Other(String),
}

impl From<PutMutableError> for PublishError {
    fn from(value: PutMutableError) -> Self {
        match value {
            PutMutableError::Query(error) => match error {
                nostrline::errors::PutQueryError::Timeout => PublishError::Timeout,
                nostrline::errors::PutQueryError::NoClosestNodes => PublishError::NoClosestNodes,
                nostrline::errors::PutQueryError::ErrorResponse(error) => {
                    PublishError::ErrorResponse {
                        code: error.code,
                        description: error.description,
                    }
                }
                other => PublishError::Other(other.to_string()),
            },
            PutMutableError::Concurrency(_) => PublishError::NotMostRecent,
            other => PublishError::Other(other.to_string()),
        }
    }
}

/// DHT resolve error.
#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq, Hash)]
pub enum ResolveError {
    /// DHT query did not query any nodes.
    #[error("no DHT nodes were queried")]
    NoNodesQueried,

    /// DHT query did not receive any responses.
    #[error("no queried DHT nodes responded")]
    NoNodesResponded,

    /// DHT query did not receive any usable responses.
    #[error("no responded DHT nodes returned usable response")]
    NoUsableResponses,

    /// No signed packet was found.
    #[error("signed packet not found")]
    NotFound,

    /// DHT returned mutable values for the key, but none were valid signed packets.
    #[error("DHT mutable item at seq {seq} is not a valid signed packet")]
    InvalidSignedPacket {
        /// Mutable item sequence number.
        seq: i64,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn latest_sequence_conflict_maps_to_not_most_recent() {
        let error = PutMutableError::Concurrency(nostrline::errors::ConcurrencyError::ConflictRisk);

        assert_eq!(PublishError::from(error), PublishError::NotMostRecent);
    }

    #[test]
    fn timeout_maps_to_timeout() {
        let error = PutMutableError::Query(nostrline::errors::PutQueryError::Timeout);

        assert_eq!(PublishError::from(error), PublishError::Timeout);
    }
}
