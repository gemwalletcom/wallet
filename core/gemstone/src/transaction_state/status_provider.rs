use primitives::{
    Chain, DateTime, Transaction, TransactionChange, TransactionDirection, TransactionMetadata, TransactionState, TransactionStateRequest, TransactionType, TransactionUpdate, chain_transaction_timeout, swap_transaction_timeout,
};
use std::sync::Arc;
use std::time::Duration;
use swapper::{SwapResult, SwapResultRequest, SwapperProvider, swapper::GemSwapper};

use crate::gateway::ChainClientFactory;
use crate::gateway::map_network_error;

use super::TransactionStatusError;

pub struct SwapStateRequest {
    pub transaction: TransactionStateRequest,
    pub state: TransactionState,
    pub swap_provider: SwapperProvider,
    pub destination_chain: Chain,
    pub swap_result: SwapResultRequest,
}

pub struct StatusProvider {
    chain_factory: Arc<ChainClientFactory>,
    swapper: GemSwapper,
}

impl StatusProvider {
    pub fn new(chain_factory: Arc<ChainClientFactory>, swapper: GemSwapper) -> Self {
        Self { chain_factory, swapper }
    }

    pub async fn get(&self, chain: Chain, request: TransactionStateRequest) -> Result<TransactionUpdate, TransactionStatusError> {
        let created_at = request.created_at;
        let result = self.chain_status(chain, request).await;
        get_transaction_update(chain, None, created_at, result)
    }

    async fn get_swap_status(&self, chain: Chain, request: SwapStateRequest) -> Result<TransactionUpdate, TransactionStatusError> {
        let created_at = request.transaction.created_at;
        let destination_chain = request.destination_chain;
        let result = self.swap_transaction_status(chain, request).await;
        get_transaction_update(chain, Some(destination_chain), created_at, result)
    }

    pub async fn get_update(&self, transaction: &Transaction) -> Result<TransactionUpdate, TransactionStatusError> {
        let chain = transaction.asset_id.chain;
        let request = TransactionStateRequest {
            id: transaction.id.hash.clone(),
            sender_address: status_address(transaction),
            created_at: transaction.created_at,
            block_number: transaction.block_number.as_deref().and_then(|number| number.parse().ok()).unwrap_or_default(),
        };

        let route = swap_route(transaction);
        if route.is_none() && transaction.transaction_type == TransactionType::Swap && transaction.state == TransactionState::InTransit {
            return Ok(TransactionUpdate::new_state(transaction.state));
        }

        let update = match route {
            Some((swap_provider, destination_chain)) => {
                let request = SwapStateRequest {
                    transaction: request,
                    state: transaction.state,
                    swap_provider,
                    destination_chain,
                    swap_result: SwapResultRequest::from(transaction),
                };
                self.get_swap_status(chain, request).await?
            }
            None => self.get(chain, request).await?,
        };

        Ok(TransactionUpdate {
            state: transaction.state.merged_with(update.state),
            changes: update.changes,
        })
    }

    async fn swap_transaction_status(&self, chain: Chain, request: SwapStateRequest) -> Result<TransactionUpdate, TransactionStatusError> {
        if !request.swap_provider.is_cross_chain() {
            return self.chain_status(chain, request.transaction).await;
        }
        self.cross_chain_swap_status(chain, request).await
    }

    async fn cross_chain_swap_status(&self, chain: Chain, request: SwapStateRequest) -> Result<TransactionUpdate, TransactionStatusError> {
        match request.state {
            TransactionState::Pending => {
                let source_chain_update = self.chain_status(chain, request.transaction).await?;
                Ok(pending_cross_chain_swap_update(source_chain_update))
            }
            TransactionState::InTransit => self.swap_provider_status(request.swap_provider, &request.swap_result).await,
            state @ (TransactionState::Confirmed | TransactionState::Failed | TransactionState::Reverted | TransactionState::Refunded) => Ok(TransactionUpdate::new_state(state)),
        }
    }

    async fn chain_status(&self, chain: Chain, request: TransactionStateRequest) -> Result<TransactionUpdate, TransactionStatusError> {
        let provider = self.chain_factory.create(chain)?;
        provider.get_transaction_status(request).await.map_err(|error| TransactionStatusError::from(map_network_error(error)))
    }

    async fn swap_provider_status(&self, provider: SwapperProvider, request: &SwapResultRequest) -> Result<TransactionUpdate, TransactionStatusError> {
        let result = self.swapper.get_swap_result(provider, request).await.map_err(|error| TransactionStatusError::NetworkError(error.to_string()))?;
        Ok(in_transit_swap_update(result))
    }
}

fn in_transit_swap_update(result: SwapResult) -> TransactionUpdate {
    let state = result.status.transaction_state().unwrap_or(TransactionState::InTransit);
    let eta_in_seconds = if state.is_completed() { 0 } else { result.eta_in_seconds.unwrap_or_default() };
    let changes = result
        .metadata
        .map(|metadata| TransactionChange::Metadata(TransactionMetadata::Swap(metadata)))
        .into_iter()
        .chain([TransactionChange::ConfirmationEtaSeconds(eta_in_seconds)])
        .collect();
    TransactionUpdate::new(state, changes)
}

fn pending_cross_chain_swap_update(source_update: TransactionUpdate) -> TransactionUpdate {
    match source_update.state {
        TransactionState::Confirmed => TransactionUpdate::new(
            TransactionState::InTransit,
            source_update
                .changes
                .into_iter()
                .filter(|change| !matches!(change, TransactionChange::ConfirmationEtaSeconds(_)))
                .chain([TransactionChange::ConfirmationEtaSeconds(0)])
                .collect(),
        ),
        _ => source_update,
    }
}

fn transaction_timeout(chain: Chain, destination_chain: Option<Chain>, state: TransactionState) -> Option<Duration> {
    match state {
        TransactionState::Pending => Some(chain_transaction_timeout(chain)),
        TransactionState::InTransit => Some(swap_transaction_timeout(chain, destination_chain.unwrap_or(chain))),
        TransactionState::Confirmed | TransactionState::Failed | TransactionState::Reverted | TransactionState::Refunded => None,
    }
}

fn status_address(transaction: &Transaction) -> String {
    match (transaction.asset_id.chain, &transaction.direction) {
        (Chain::Lightning, TransactionDirection::Incoming) => transaction.to.clone(),
        _ => transaction.from.clone(),
    }
}

fn get_transaction_update(chain: Chain, destination_chain: Option<Chain>, created_at: DateTime, result: Result<TransactionUpdate, TransactionStatusError>) -> Result<TransactionUpdate, TransactionStatusError> {
    let elapsed = created_at.elapsed();
    let pending_expired = elapsed > chain_transaction_timeout(chain);

    match result {
        Ok(update) => Ok(if transaction_timeout(chain, destination_chain, update.state).is_some_and(|timeout| elapsed > timeout) {
            let changes = if update.state == TransactionState::InTransit {
                vec![TransactionChange::ConfirmationEtaSeconds(0)]
            } else {
                Vec::new()
            };
            TransactionUpdate::new(TransactionState::Failed, changes)
        } else {
            update
        }),
        err @ Err(TransactionStatusError::Offline | TransactionStatusError::NetworkError(_)) => err,
        Err(_) if pending_expired => Ok(TransactionUpdate::new_state(TransactionState::Failed)),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_spark::provider::transactions_mapper::map_payment;
    use gem_spark::{LightningPayment, LightningPaymentDirection, LightningPaymentStatus};
    use num_bigint::BigUint;
    use primitives::{DurationExt, SwapProvider, TransactionSwapMetadata, swap::SwapStatus};

    #[test]
    fn test_status_address() {
        for direction in [LightningPaymentDirection::Incoming, LightningPaymentDirection::Outgoing] {
            let payment = LightningPayment::mock(direction, LightningPaymentStatus::Pending);
            assert_eq!(status_address(&map_payment("spark1address", &payment)), "spark1address");
        }
        let received = Transaction::mock_with_state(TransactionType::Transfer, TransactionState::Pending, TransactionDirection::Incoming);
        assert_eq!(status_address(&received), received.from);
    }

    #[test]
    fn test_get_transaction_update() {
        let chain = Chain::Ethereum;
        let now = DateTime::now;

        assert_eq!(
            get_transaction_update(chain, None, now(), Ok(TransactionUpdate::new_state(TransactionState::Pending))).unwrap().state,
            TransactionState::Pending
        );
        assert_eq!(
            get_transaction_update(chain, None, DateTime::UNIX_EPOCH, Ok(TransactionUpdate::new_state(TransactionState::Pending))).unwrap().state,
            TransactionState::Failed
        );
        assert_eq!(
            get_transaction_update(chain, Some(Chain::Solana), now() - Duration::from_hours(3), Ok(TransactionUpdate::new_state(TransactionState::InTransit)))
                .unwrap()
                .state,
            TransactionState::InTransit
        );
        assert_eq!(
            get_transaction_update(chain, Some(chain), now() - Duration::from_hours(3), Ok(TransactionUpdate::new_state(TransactionState::InTransit)))
                .unwrap()
                .state,
            TransactionState::InTransit,
            "a same-chain swap through a cross-chain provider waits for the provider too"
        );
        assert_eq!(
            get_transaction_update(chain, Some(chain), now() - Duration::days(8), Ok(TransactionUpdate::new_state(TransactionState::InTransit))).unwrap(),
            TransactionUpdate::new(TransactionState::Failed, vec![TransactionChange::ConfirmationEtaSeconds(0)])
        );
        assert_eq!(
            get_transaction_update(chain, Some(Chain::Solana), DateTime::UNIX_EPOCH, Ok(TransactionUpdate::new_state(TransactionState::Confirmed)))
                .unwrap()
                .state,
            TransactionState::Confirmed
        );
    }

    #[test]
    fn test_pending_cross_chain_swap_update() {
        let source_update = TransactionUpdate::new(
            TransactionState::Confirmed,
            vec![
                TransactionChange::HashChange {
                    old: "broadcast_hash".into(),
                    new: "source_hash".into(),
                },
                TransactionChange::NetworkFee(BigUint::from(123_u32)),
                TransactionChange::ConfirmationEtaSeconds(60),
            ],
        );

        let update = pending_cross_chain_swap_update(source_update);

        assert_eq!(update.state, TransactionState::InTransit);
        assert_eq!(
            update.changes,
            vec![
                TransactionChange::HashChange {
                    old: "broadcast_hash".into(),
                    new: "source_hash".into(),
                },
                TransactionChange::NetworkFee(BigUint::from(123_u32)),
                TransactionChange::ConfirmationEtaSeconds(0),
            ]
        );

        let pending = pending_cross_chain_swap_update(TransactionUpdate::new_state(TransactionState::Pending));

        assert_eq!(pending.state, TransactionState::Pending);
        assert!(pending.changes.is_empty());
    }

    #[test]
    fn test_in_transit_swap_update() {
        let metadata = TransactionSwapMetadata::new(Chain::Ton.as_asset_id(), BigUint::from(1000000u64), Chain::Solana.as_asset_id(), BigUint::from(966847u64), SwapProvider::NearIntents);
        let completed = in_transit_swap_update(SwapResult {
            status: SwapStatus::Completed,
            metadata: Some(metadata.clone()),
            eta_in_seconds: Some(120),
        });
        let pending = in_transit_swap_update(SwapResult {
            status: SwapStatus::Pending,
            metadata: None,
            eta_in_seconds: Some(120),
        });
        let missing = in_transit_swap_update(SwapResult::pending());
        assert_eq!(completed.state, TransactionState::Confirmed);
        assert!(completed.changes.contains(&TransactionChange::Metadata(TransactionMetadata::Swap(metadata))));
        assert_eq!(pending.state, TransactionState::InTransit);
        assert_eq!(pending.changes, vec![TransactionChange::ConfirmationEtaSeconds(120)]);
        assert_eq!(missing.changes, vec![TransactionChange::ConfirmationEtaSeconds(0)]);
        assert_eq!(completed.changes.last(), Some(&TransactionChange::ConfirmationEtaSeconds(0)));
    }
}

fn swap_route(transaction: &Transaction) -> Option<(SwapperProvider, Chain)> {
    let metadata = transaction.swap_metadata()?;
    let provider = metadata.swap_provider()?;
    Some((provider, metadata.to_asset.chain))
}

#[cfg(test)]
mod swap_route_tests {
    use super::swap_route;
    use num_bigint::BigUint;
    use primitives::{AssetId, Chain, SwapProvider, Transaction, TransactionSwapMetadata};
    use serde_json::json;

    #[test]
    fn test_swap_route() {
        assert!(swap_route(&Transaction { metadata: None, ..Transaction::mock() }).is_none());
        assert!(
            swap_route(&Transaction {
                metadata: Some(json!({"fromAsset":"ethereum","fromValue":"1","toAsset":"solana","toValue":"2"})),
                ..Transaction::mock()
            })
            .is_none()
        );
        assert!(
            swap_route(&Transaction {
                metadata: Some(json!({"fromAsset":"ethereum","fromValue":"1","toAsset":"solana","toValue":"2","provider":"nope"})),
                ..Transaction::mock()
            })
            .is_none()
        );

        let metadata = TransactionSwapMetadata::new(AssetId::from_chain(Chain::Ethereum), BigUint::from(1u64), AssetId::from_chain(Chain::Solana), BigUint::from(2u64), SwapProvider::Thorchain);
        let route = swap_route(&Transaction {
            metadata: Some(serde_json::to_value(metadata).unwrap()),
            ..Transaction::mock()
        });
        assert_eq!(route, Some((SwapProvider::Thorchain, Chain::Solana)));
    }
}
