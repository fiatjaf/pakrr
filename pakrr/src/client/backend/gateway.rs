use std::time::Duration;

use futures_buffered::FuturesUnorderedBounded;
use futures_lite::StreamExt;
use url::Url;

use super::publish_result_accumulator::PublishResultAccumulator;
use super::resolve_result_accumulator::ResolveResultAccumulator;
use super::{BackendResolvePolicy, CacheContext};
use crate::client::{PublishError, ResolveError};
use crate::gateway_client::{GatewayClient, GatewayError};
use crate::{PublicKey, ResolvePolicy, SignedPacket, StoredNodeCount, Timestamp};

#[derive(Clone, Debug)]
pub(in crate::client) struct GatewayBackend {
    gateways: Vec<GatewayClient>,
}

struct GatewayResolveOptions<'a> {
    gateway_policy: ResolvePolicy,
    cache_context: Option<CacheContext<'a>>,
    request_lower_bound: Option<Timestamp>,
    complete_on_first_acceptable: bool,
}

impl<'a> From<BackendResolvePolicy<'a>> for GatewayResolveOptions<'a> {
    fn from(policy: BackendResolvePolicy<'a>) -> Self {
        match policy {
            BackendResolvePolicy::CacheOnly => Self {
                gateway_policy: ResolvePolicy::CacheOnly,
                cache_context: None,
                request_lower_bound: None,
                complete_on_first_acceptable: true,
            },
            BackendResolvePolicy::CacheFirst(context) => Self {
                gateway_policy: ResolvePolicy::CacheFirst,
                cache_context: Some(context),
                request_lower_bound: context.gateway_request_lower_bound(),
                complete_on_first_acceptable: true,
            },
            BackendResolvePolicy::NetworkOnly => Self {
                gateway_policy: ResolvePolicy::NetworkOnly,
                cache_context: None,
                request_lower_bound: None,
                complete_on_first_acceptable: false,
            },
        }
    }
}

impl GatewayBackend {
    pub(super) fn new(
        gateways: Vec<Url>,
        timeout: Duration,
        client: Option<reqwest::Client>,
    ) -> Result<Self, GatewayError> {
        let client = match client {
            Some(client) => client,
            None => reqwest::Client::builder()
                .build()
                .map_err(|e| GatewayError::Build(e.to_string()))?,
        };
        let gateways = gateways
            .into_iter()
            .map(|url| GatewayClient::new(url, client.clone(), timeout))
            .collect::<Result<Vec<_>, _>>()?;

        Ok(Self { gateways })
    }

    pub(super) async fn publish(
        &self,
        packet: &SignedPacket,
    ) -> Result<StoredNodeCount, PublishError> {
        let mut requests: FuturesUnorderedBounded<_> = self
            .gateways
            .iter()
            .map(|gateway| gateway.publish(packet))
            .collect();

        let mut accumulator = PublishResultAccumulator::default();
        while let Some(result) = requests.next().await {
            accumulator.record_result(result.map_err(Into::into));
        }
        accumulator.into_result()
    }

    pub(super) async fn resolve(
        &self,
        key: &PublicKey,
        policy: BackendResolvePolicy<'_>,
    ) -> Result<SignedPacket, ResolveError> {
        let options = GatewayResolveOptions::from(policy);
        let mut requests: FuturesUnorderedBounded<_> = self
            .gateways
            .iter()
            .map(|gateway| gateway.resolve(key, options.gateway_policy, options.request_lower_bound))
            .collect();

        let mut accumulator = ResolveResultAccumulator::new(options.cache_context);
        while let Some(result) = requests.next().await {
            let acceptable = accumulator.record_result(result.map_err(Into::into));
            if acceptable && options.complete_on_first_acceptable {
                break;
            }
        }
        accumulator.into_result()
    }
}
