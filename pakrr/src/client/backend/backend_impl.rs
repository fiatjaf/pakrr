#[cfg(gateways)]
use std::time::Duration;
#[cfg(gateways)]
use url::Url;

use crate::client::{BuildError, PublishError, ResolveError};
#[cfg(dht)]
use crate::dht::{DhtClient, DhtConfig};
use crate::{PublicKey, SignedPacket, StoredNodeCount};

#[cfg(all(dht, gateways))]
use super::combined::CombinedBackend;
#[cfg(dht)]
use super::dht::DhtBackend;
#[cfg(gateways)]
use super::gateway::GatewayBackend;
use super::BackendResolvePolicy;

#[derive(Debug)]
pub(in crate::client) enum Backend {
    #[cfg(gateways)]
    Gateway(GatewayBackend),
    #[cfg(dht)]
    Dht(DhtBackend),
    #[cfg(all(dht, gateways))]
    Combined(CombinedBackend),
}

impl Backend {
    #[cfg(gateways)]
    pub(in crate::client) fn gateway(
        gateways: Vec<Url>,
        request_timeout: Duration,
        reqwest_client: Option<reqwest::Client>,
    ) -> Result<Self, BuildError> {
        if gateways.is_empty() {
            return Err(BuildError::EmptyListOfGateways);
        }
        let backend = GatewayBackend::new(gateways, request_timeout, reqwest_client)
            .map_err(BuildError::GatewayBuildError)?;
        Ok(Self::Gateway(backend))
    }

    #[cfg(dht)]
    pub(in crate::client) fn dht(config: DhtConfig) -> Result<Self, BuildError> {
        let client = DhtClient::build(config).map_err(BuildError::DhtBuildError)?;
        Ok(Self::Dht(DhtBackend::new(client)))
    }

    /// Combine a DHT backend with a gateway backend into a combined backend.
    ///
    /// Returns [`Some`] when one backend is [`Backend::Dht`] and the other is
    /// [`Backend::Gateway`], preserving both as a [`Backend::Combined`]. Returns
    /// [`None`] for any unsupported pairing.
    pub(in crate::client) fn checked_combine(self, other: Self) -> Option<Self> {
        match (self, other) {
            #[cfg(all(dht, gateways))]
            (Self::Dht(dht), Self::Gateway(gateway)) | (Self::Gateway(gateway), Self::Dht(dht)) => {
                Some(Self::Combined(CombinedBackend::new(gateway, dht)))
            }
            _ => None,
        }
    }

    pub(in crate::client) async fn publish(
        &self,
        packet: &SignedPacket,
    ) -> Result<StoredNodeCount, PublishError> {
        match self {
            #[cfg(gateways)]
            Self::Gateway(gateway) => gateway.publish(packet).await,
            #[cfg(dht)]
            Self::Dht(dht) => dht.publish(packet).await,
            #[cfg(all(dht, gateways))]
            Self::Combined(combined) => combined.publish(packet).await,
        }
    }

    pub(in crate::client) async fn resolve(
        &self,
        public_key: &PublicKey,
        policy: BackendResolvePolicy<'_>,
    ) -> Result<SignedPacket, ResolveError> {
        match self {
            #[cfg(gateways)]
            Self::Gateway(gateway) => gateway.resolve(public_key, policy).await,
            #[cfg(dht)]
            Self::Dht(dht) => dht.resolve(public_key, policy).await,
            #[cfg(all(dht, gateways))]
            Self::Combined(combined) => combined.resolve(public_key, policy).await,
        }
    }
}
