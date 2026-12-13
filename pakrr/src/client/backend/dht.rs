use crate::dht::DhtClient;
use crate::{PublicKey, SignedPacket, StoredNodeCount};

use crate::client::{PublishError, ResolveError};

use super::{
    resolve_result_accumulator::ResolveResultAccumulator, BackendResolvePolicy, CacheContext,
};

#[derive(Debug)]
pub(in crate::client) struct DhtBackend {
    client: DhtClient,
}

impl DhtBackend {
    pub(super) fn new(client: DhtClient) -> Self {
        Self { client }
    }

    pub(super) async fn publish(
        &self,
        signed_packet: &SignedPacket,
    ) -> Result<StoredNodeCount, PublishError> {
        self.client.publish(signed_packet).await.map_err(Into::into)
    }

    pub(super) async fn resolve(
        &self,
        public_key: &PublicKey,
        policy: BackendResolvePolicy<'_>,
    ) -> Result<SignedPacket, ResolveError> {
        match policy {
            BackendResolvePolicy::CacheOnly => Err(ResolveError::NotFound),
            BackendResolvePolicy::CacheFirst(context) => {
                self.resolve_cache_first(public_key, context).await
            }
            BackendResolvePolicy::NetworkOnly => {
                let response = self.client.resolve(public_key, None).await;
                response.complete().await.most_recent.map_err(Into::into)
            }
        }
    }

    async fn resolve_cache_first(
        &self,
        public_key: &PublicKey,
        cache_context: CacheContext<'_>,
    ) -> Result<SignedPacket, ResolveError> {
        let response = self
            .client
            .resolve(public_key, cache_context.dht_request_lower_bound())
            .await;

        let mut accumulator = ResolveResultAccumulator::new(Some(cache_context));
        if let Some(packet) = response.first() {
            if accumulator.record_result(Ok(packet.clone())) {
                return accumulator.into_result();
            }
        }

        let outcome = response.complete().await;
        accumulator.record_result(outcome.most_recent.map_err(Into::into));
        accumulator.into_result()
    }
}
