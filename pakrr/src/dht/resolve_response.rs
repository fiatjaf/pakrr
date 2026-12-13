use std::{fmt, future::Future, pin::Pin};

use super::ResolveError;
use crate::SignedPacket;

type ResolveCompletion = Pin<Box<dyn Future<Output = ResolveOutcome> + Send + 'static>>;

/// DHT resolve response with an optional first packet and a completion future.
pub struct ResolveResponse {
    first: Option<SignedPacket>,
    completion: ResolveCompletion,
}

impl ResolveResponse {
    pub(crate) fn new(
        first: Option<SignedPacket>,
        completion: impl Future<Output = ResolveOutcome> + Send + 'static,
    ) -> Self {
        Self {
            first,
            completion: Box::pin(completion),
        }
    }

    /// First valid signed packet returned by the DHT query.
    pub fn first(&self) -> Option<&SignedPacket> {
        self.first.as_ref()
    }

    /// Finish the DHT query and return the most recent value.
    pub async fn complete(self) -> ResolveOutcome {
        self.completion.await
    }
}

impl fmt::Debug for ResolveResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ResolveResponse")
            .field("first", &self.first)
            .finish_non_exhaustive()
    }
}

/// Completed DHT resolve result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolveOutcome {
    /// Most recent valid signed packet returned by the DHT query.
    pub most_recent: Result<SignedPacket, ResolveError>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn signed_packet() -> SignedPacket {
        crate::SignedPacket::builder()
            .address(
                "_derp_region.iroh.".try_into().unwrap(),
                "1.1.1.1".parse().unwrap(),
                30,
            )
            .sign(&crate::Keypair::random())
            .unwrap()
    }

    #[test]
    fn resolve_response_exposes_first_packet() {
        let first = signed_packet();
        let response = ResolveResponse::new(Some(first.clone()), async move {
            ResolveOutcome {
                most_recent: Ok(signed_packet()),
            }
        });

        assert_eq!(response.first(), Some(&first));
    }

    #[test]
    fn resolve_response_completion_returns_resolve_outcome() {
        let first = signed_packet();
        let most_recent = signed_packet();
        let expected_packet = most_recent.clone();
        let response = ResolveResponse::new(Some(first), async move {
            ResolveOutcome {
                most_recent: Ok(most_recent),
            }
        });

        let resolved = futures_lite::future::block_on(response.complete());

        assert_eq!(resolved.most_recent, Ok(expected_packet));
    }
}
