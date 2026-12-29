use num_bigint::{BigInt, BigUint};

use crate::{AssetBalanceChange, AssetId, Transaction, TransactionAssetValue, transaction_metadata_types::TransactionAssetTransfer, transaction_state::TransactionState, transaction_type::TransactionType};

impl Transaction {
    pub fn balance_changes(&self, address: &str) -> Vec<AssetBalanceChange> {
        let changes = self.balance_transfers().into_iter().flat_map(|transfer| {
            let value = BigInt::from(transfer.asset.value);
            let sent = (transfer.from == address).then(|| (transfer.asset.asset_id.clone(), -value.clone()));
            let received = (transfer.to == address).then_some((transfer.asset.asset_id, value));
            sent.into_iter().chain(received)
        });
        AssetBalanceChange::combine(changes.map(|(asset_id, value)| AssetBalanceChange {
            asset_id,
            value,
            created_at: self.created_at,
        }))
    }

    fn balance_transfers(&self) -> Vec<TransactionAssetTransfer> {
        match self.state {
            TransactionState::Pending | TransactionState::InTransit => vec![],
            _ if self.asset_id.chain.is_utxo() => self.utxo_transfers(),
            TransactionState::Failed | TransactionState::Reverted | TransactionState::Refunded => vec![self.fee_transfer()],
            TransactionState::Confirmed => [self.asset_transfers(), vec![self.fee_transfer()]].concat(),
        }
    }

    fn asset_transfers(&self) -> Vec<TransactionAssetTransfer> {
        match self.transaction_type {
            TransactionType::Transfer | TransactionType::SmartContractCall => {
                let transfers = self.asset_transfers_metadata().map(|metadata| metadata.asset_transfers).unwrap_or_default();
                match transfers.iter().any(|transfer| transfer.asset.asset_id == self.asset_id) {
                    true => transfers,
                    false => [transfers, vec![transfer(&self.asset_id, &self.from, &self.to, &self.value)]].concat(),
                }
            }
            TransactionType::Swap => self
                .swap_metadata()
                .map(|swap| vec![transfer(&swap.from.asset_id, &self.from, "", &swap.from.value), transfer(&swap.to.asset_id, "", &self.from, &swap.to.value)])
                .unwrap_or_default(),
            TransactionType::TransferNFT
            | TransactionType::TokenApproval
            | TransactionType::StakeDelegate
            | TransactionType::StakeUndelegate
            | TransactionType::StakeRewards
            | TransactionType::StakeRedelegate
            | TransactionType::StakeWithdraw
            | TransactionType::StakeFreeze
            | TransactionType::StakeUnfreeze
            | TransactionType::AssetActivation
            | TransactionType::PerpetualOpenPosition
            | TransactionType::PerpetualClosePosition
            | TransactionType::PerpetualModifyPosition
            | TransactionType::EarnDeposit
            | TransactionType::EarnWithdraw => vec![],
        }
    }

    fn fee_transfer(&self) -> TransactionAssetTransfer {
        transfer(&self.fee_asset_id, &self.from, "", &self.fee)
    }

    fn utxo_transfers(&self) -> Vec<TransactionAssetTransfer> {
        let inputs = self.utxo_inputs.iter().flatten().map(|input| transfer(&self.asset_id, &input.address, "", &input.value));
        let outputs = self.utxo_outputs.iter().flatten().map(|output| transfer(&self.asset_id, "", &output.address, &output.value));
        inputs.chain(outputs).collect()
    }
}

fn transfer(asset_id: &AssetId, from: &str, to: &str, value: &BigUint) -> TransactionAssetTransfer {
    TransactionAssetTransfer {
        asset: TransactionAssetValue::new(asset_id.clone(), value.clone()),
        from: from.to_string(),
        to: to.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::{Chain, SwapProvider, TransactionSwapMetadata, transaction_utxo::TransactionUtxoInput};

    const WALLET: &str = "wallet";
    const OTHER: &str = "other";
    const VALUE: u32 = 100;
    const FEE: u32 = 2;

    fn bnb() -> AssetId {
        AssetId::from_chain(Chain::SmartChain)
    }

    fn usdc() -> AssetId {
        AssetId::from_token(Chain::SmartChain, "usdc")
    }

    fn usdt() -> AssetId {
        AssetId::from_token(Chain::SmartChain, "usdt")
    }

    fn transaction(asset_id: AssetId, transaction_type: TransactionType, from: &str, to: &str) -> Transaction {
        Transaction {
            from: from.to_string(),
            to: to.to_string(),
            fee: BigUint::from(FEE),
            fee_asset_id: bnb(),
            ..Transaction::mock_with_params(asset_id, transaction_type, BigUint::from(VALUE))
        }
    }

    fn swap(from_asset: AssetId, to_asset: AssetId) -> Transaction {
        let metadata = TransactionSwapMetadata::new(from_asset.clone(), BigUint::from(VALUE), to_asset, BigUint::from(7u32), SwapProvider::Thorchain);
        Transaction {
            metadata: serde_json::to_value(metadata).ok(),
            ..transaction(from_asset, TransactionType::Swap, WALLET, "vault")
        }
    }

    fn with_transfers(transaction: Transaction, transfers: Vec<TransactionAssetTransfer>) -> Transaction {
        Transaction {
            metadata: Transaction::mock_with_asset_transfers(transfers).metadata,
            ..transaction
        }
    }

    fn changes(transaction: &Transaction, address: &str) -> HashMap<AssetId, i32> {
        let changes = transaction.balance_changes(address);
        assert!(changes.iter().all(|change| change.created_at == transaction.created_at));
        changes.into_iter().map(|change| (change.asset_id, change.value.try_into().unwrap())).collect()
    }

    #[test]
    fn test_balance_changes_of_a_transfer() {
        let token = transaction(usdc(), TransactionType::Transfer, WALLET, OTHER);
        assert_eq!(changes(&token, WALLET), HashMap::from([(usdc(), -100), (bnb(), -2)]), "a token leaves and its fee is paid in the coin");
        assert_eq!(changes(&token, OTHER), HashMap::from([(usdc(), 100)]), "the receiver pays no fee");
        assert_eq!(changes(&token, "stranger"), HashMap::new());

        let coin = transaction(bnb(), TransactionType::Transfer, WALLET, OTHER);
        assert_eq!(changes(&coin, WALLET), HashMap::from([(bnb(), -102)]), "a coin leaves together with its fee");
        assert_eq!(changes(&coin, OTHER), HashMap::from([(bnb(), 100)]));

        let own = transaction(bnb(), TransactionType::Transfer, WALLET, WALLET);
        assert_eq!(changes(&own, WALLET), HashMap::from([(bnb(), -2)]), "a transfer to yourself costs only its fee");

        let fee_in_token = Transaction { fee_asset_id: usdc(), ..token };
        assert_eq!(changes(&fee_in_token, WALLET), HashMap::from([(usdc(), -102)]), "a fee paid in the token comes out of the token");
    }

    #[test]
    fn test_balance_changes_of_several_assets_at_once() {
        let batch = with_transfers(
            transaction(usdc(), TransactionType::Transfer, WALLET, OTHER),
            vec![
                transfer(&usdc(), WALLET, OTHER, &BigUint::from(60u32)),
                transfer(&usdc(), WALLET, "third", &BigUint::from(40u32)),
                transfer(&usdt(), WALLET, OTHER, &BigUint::from(5u32)),
                transfer(&bnb(), OTHER, WALLET, &BigUint::from(9u32)),
            ],
        );
        assert_eq!(changes(&batch, WALLET), HashMap::from([(usdc(), -100), (usdt(), -5), (bnb(), 7)]));
        assert_eq!(changes(&batch, OTHER), HashMap::from([(usdc(), 60), (usdt(), 5), (bnb(), -9)]));
        assert_eq!(changes(&batch, "third"), HashMap::from([(usdc(), 40)]));

        let call = with_transfers(transaction(bnb(), TransactionType::SmartContractCall, WALLET, OTHER), vec![transfer(&usdc(), OTHER, WALLET, &BigUint::from(30u32))]);
        assert_eq!(changes(&call, WALLET), HashMap::from([(usdc(), 30), (bnb(), -102)]), "a contract call moves its tokens and the coin sent with it");
    }

    #[test]
    fn test_balance_changes_of_a_swap() {
        let bitcoin = AssetId::from_chain(Chain::Bitcoin);

        assert_eq!(changes(&swap(usdc(), usdt()), WALLET), HashMap::from([(usdc(), -100), (usdt(), 7), (bnb(), -2)]));
        assert_eq!(changes(&swap(bnb(), usdc()), WALLET), HashMap::from([(bnb(), -102), (usdc(), 7)]), "selling the coin also pays its fee");
        assert_eq!(changes(&swap(usdc(), bnb()), WALLET), HashMap::from([(usdc(), -100), (bnb(), 5)]), "the fee comes out of the coin bought");
        assert_eq!(
            changes(&swap(usdc(), bitcoin.clone()), WALLET),
            HashMap::from([(usdc(), -100), (bitcoin, 7), (bnb(), -2)]),
            "the sender receives what another network pays out"
        );
        assert_eq!(changes(&swap(usdc(), usdt()), "vault"), HashMap::new());
    }

    #[test]
    fn test_balance_changes_follow_the_state() {
        for transaction in [transaction(usdc(), TransactionType::Transfer, WALLET, OTHER), swap(usdc(), usdt()), swap(bnb(), usdc())] {
            for state in [TransactionState::Pending, TransactionState::InTransit] {
                assert_eq!(changes(&Transaction { state, ..transaction.clone() }, WALLET), HashMap::new(), "{state:?} moves nothing yet");
            }
            for state in [TransactionState::Failed, TransactionState::Reverted, TransactionState::Refunded] {
                assert_eq!(changes(&Transaction { state, ..transaction.clone() }, WALLET), HashMap::from([(bnb(), -2)]), "{state:?} costs only the fee");
            }
        }
    }

    #[test]
    fn test_every_transaction_type_pays_its_fee_once() {
        for transaction_type in TransactionType::all() {
            let changes = changes(&transaction(usdc(), transaction_type.clone(), WALLET, OTHER), WALLET);
            assert_eq!(changes.get(&bnb()), Some(&-2), "{transaction_type:?}");
            let moved = changes.get(&usdc()).copied();
            match transaction_type {
                TransactionType::Transfer | TransactionType::SmartContractCall => assert_eq!(moved, Some(-100), "{transaction_type:?}"),
                _ => assert_eq!(moved, None, "{transaction_type:?} leaves the asset in the wallet"),
            }
        }
    }

    #[test]
    fn test_balance_changes_of_utxo_transaction() {
        let output = |address: &str, value: u32| TransactionUtxoInput::new(address.to_string(), BigUint::from(value));
        let transaction = Transaction::mock_utxo(vec![output(WALLET, 60), output(WALLET, 50)], vec![output(OTHER, 70), output(WALLET, 38)]);
        let bitcoin = AssetId::from_chain(Chain::Bitcoin);

        assert_eq!(changes(&transaction, WALLET), HashMap::from([(bitcoin.clone(), -72)]), "the inputs minus the change include the fee");
        assert_eq!(changes(&transaction, OTHER), HashMap::from([(bitcoin, 70)]));
    }
}
