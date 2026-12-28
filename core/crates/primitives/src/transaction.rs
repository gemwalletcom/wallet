use crate::{
    AddressName, AssetAddress, AssetBalanceChange, NFTAssetId, TransactionId, TransactionNFTTransferMetadata, TransactionPaymentMetadata, TransactionPerpetualMetadata, TransactionSwapMetadata,
    asset_id::AssetId,
    transaction_direction::TransactionDirection,
    transaction_metadata_types::{TransactionAssetTransfer, TransactionAssetTransfersMetadata},
    transaction_state::TransactionState,
    transaction_type::TransactionType,
    transaction_utxo::TransactionUtxoInput,
};

use crate::DateTime;
use model_derive::Model;
use num_bigint::{BigInt, BigUint};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, vec};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TransactionsResponse {
    pub transactions: Vec<Transaction>,
    pub address_names: Vec<AddressName>,
}

impl TransactionsResponse {
    pub fn new(transactions: Vec<Transaction>, address_names: Vec<AddressName>) -> Self {
        Self { transactions, address_names }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Model)]
#[model(swift = "Sendable, Equatable, Hashable")]
pub struct Transaction {
    pub id: TransactionId,
    #[serde(rename = "assetId")]
    pub asset_id: AssetId,
    pub from: String,
    pub to: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contract: Option<String>,
    #[serde(rename = "type")]
    pub transaction_type: TransactionType,
    pub state: TransactionState,
    #[serde(rename = "blockNumber", skip_serializing_if = "Option::is_none")]
    pub block_number: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sequence: Option<String>,
    #[serde(serialize_with = "serde_serializers::serialize_biguint", deserialize_with = "serde_serializers::deserialize_biguint_from_str")]
    pub fee: BigUint,
    #[serde(rename = "feeAssetId")]
    pub fee_asset_id: AssetId,
    #[serde(serialize_with = "serde_serializers::serialize_biguint", deserialize_with = "serde_serializers::deserialize_biguint_from_str")]
    pub value: BigUint,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memo: Option<String>,
    pub direction: TransactionDirection,
    #[serde(rename = "utxoInputs")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub utxo_inputs: Option<Vec<TransactionUtxoInput>>,
    #[serde(rename = "utxoOutputs")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub utxo_outputs: Option<Vec<TransactionUtxoInput>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<serde_json::Value>,
    #[model(skip)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<String>,
    #[serde(rename = "createdAt")]
    pub created_at: DateTime,
}

impl Transaction {
    pub fn hash(&self) -> &str {
        &self.id.hash
    }

    pub fn new(
        hash: String,
        asset_id: AssetId,
        from_address: String,
        to_address: String,
        contract: Option<String>,
        transaction_type: TransactionType,
        state: TransactionState,
        fee: BigUint,
        fee_asset_id: AssetId,
        value: BigUint,
        memo: Option<String>,
        metadata: Option<serde_json::Value>,
        created_at: DateTime,
    ) -> Self {
        Self {
            id: TransactionId::new(asset_id.chain, hash),
            asset_id,
            from: from_address,
            to: to_address,
            contract,
            transaction_type,
            state,
            block_number: Some(String::new()),
            sequence: Some(String::new()),
            fee,
            fee_asset_id,
            value,
            memo,
            direction: TransactionDirection::SelfTransfer,
            utxo_inputs: vec![].into(),
            utxo_outputs: vec![].into(),
            metadata,
            data: None,
            created_at,
        }
    }

    pub fn new_with_utxo(
        hash: String,
        asset_id: AssetId,
        transaction_type: TransactionType,
        state: TransactionState,
        fee: BigUint,
        fee_asset_id: AssetId,
        value: BigUint,
        memo: Option<String>,
        utxo_inputs: Option<Vec<TransactionUtxoInput>>,
        utxo_outputs: Option<Vec<TransactionUtxoInput>>,
        metadata: Option<serde_json::Value>,
        created_at: DateTime,
    ) -> Self {
        Self {
            id: TransactionId::new(asset_id.chain, hash),
            asset_id,
            from: String::new(),
            to: String::new(),
            contract: None,
            transaction_type,
            state,
            block_number: Some(String::new()),
            sequence: Some(String::new()),
            fee,
            fee_asset_id,
            value,
            memo,
            direction: TransactionDirection::SelfTransfer,
            utxo_inputs: utxo_inputs.unwrap_or_default().into(),
            utxo_outputs: utxo_outputs.unwrap_or_default().into(),
            metadata,
            data: None,
            created_at,
        }
    }

    pub fn is_sent(&self, address: String) -> bool {
        self.input_addresses().contains(&address) || self.from == address
    }

    pub fn input_addresses(&self) -> Vec<String> {
        self.utxo_inputs.as_ref().map_or_else(Vec::new, |v| v.iter().map(|x| x.address.clone()).collect())
    }

    pub fn output_addresses(&self) -> Vec<String> {
        self.utxo_outputs.as_ref().map_or_else(Vec::new, |v| v.iter().map(|x| x.address.clone()).collect())
    }

    pub fn sender_address(&self) -> Option<String> {
        if !self.from.is_empty() {
            return Some(self.from.clone());
        }
        self.input_addresses().into_iter().next()
    }

    pub fn recipient_address(&self) -> Option<String> {
        if !self.to.is_empty() {
            return Some(self.to.clone());
        }
        let inputs = self.input_addresses();
        self.output_addresses().into_iter().find(|address| !inputs.contains(address))
    }

    pub fn addresses(&self) -> Vec<String> {
        let mut addresses = vec![self.from.clone(), self.to.clone()];
        addresses.extend(self.input_addresses());
        addresses.extend(self.output_addresses());
        if let Some(metadata) = self.asset_transfers_metadata() {
            addresses.extend(metadata.asset_transfers.into_iter().flat_map(|transfer| [transfer.from, transfer.to]));
        }

        let mut unique = HashSet::new();
        addresses.retain(|address| !address.is_empty() && unique.insert(address.clone()));
        addresses
    }

    pub fn finalize(&self, addresses: Vec<String>) -> Self {
        if !self.asset_id.chain.is_utxo() {
            if let Some(metadata) = self.asset_transfers_metadata() {
                return self.project_asset_transfer(metadata, &addresses).unwrap_or_else(|| self.clone());
            }
            if addresses.is_empty() {
                return self.clone();
            }
            return Self {
                direction: TransactionDirection::from_parties(&self.from, &self.to, &addresses),
                ..self.clone()
            };
        }

        let (Some(utxo_inputs), Some(utxo_outputs)) = (self.utxo_inputs.as_deref(), self.utxo_outputs.as_deref()) else {
            return self.clone();
        };
        let Some(first_input) = utxo_inputs.first() else {
            return self.clone();
        };
        if addresses.is_empty() || utxo_outputs.is_empty() {
            return self.clone();
        }

        let user_set: HashSet<String> = HashSet::from_iter(addresses);
        let input_set: HashSet<String> = utxo_inputs.iter().map(|input| input.address.clone()).collect();
        let output_set: HashSet<String> = utxo_outputs.iter().map(|output| output.address.clone()).collect();

        if user_set.is_disjoint(&input_set) && user_set.is_disjoint(&output_set) {
            return self.clone();
        }

        let direction = if user_set.intersection(&input_set).next().is_some() {
            if user_set.is_superset(&output_set) { TransactionDirection::SelfTransfer } else { TransactionDirection::Outgoing }
        } else {
            TransactionDirection::Incoming
        };

        let recipient = match direction {
            TransactionDirection::Incoming => utxo_outputs
                .iter()
                .find(|output| user_set.contains(&output.address))
                .map(|output| (output.address.clone(), Self::utxo_calculate_value(utxo_outputs, &user_set))),
            TransactionDirection::Outgoing => utxo_outputs.iter().find(|output| !user_set.contains(&output.address)).map(|output| (output.address.clone(), output.value.clone())),
            TransactionDirection::SelfTransfer => utxo_outputs.first().map(|output| (output.address.clone(), Self::utxo_calculate_value(utxo_outputs, &user_set))),
        };
        let Some((to, value)) = recipient else {
            return self.clone();
        };
        let from = first_input.address.clone();
        Self { from, to, value, direction, ..self.clone() }
    }

    pub fn with_asset_transfers_for(self, addresses: &[String]) -> Self {
        let Some(metadata) = self.asset_transfers_metadata() else {
            return self;
        };
        let asset_transfers = Self::asset_transfers_for(metadata, addresses).collect::<Vec<_>>();
        Self {
            metadata: Some(asset_transfers)
                .filter(|asset_transfers| !asset_transfers.is_empty())
                .and_then(|asset_transfers| serde_json::to_value(TransactionAssetTransfersMetadata { asset_transfers }).ok()),
            ..self
        }
    }

    fn contains_address(addresses: &[String], address: &str) -> bool {
        addresses.iter().any(|candidate| candidate.eq_ignore_ascii_case(address))
    }

    fn asset_transfers_for(metadata: TransactionAssetTransfersMetadata, addresses: &[String]) -> impl Iterator<Item = TransactionAssetTransfer> + '_ {
        metadata
            .asset_transfers
            .into_iter()
            .filter(move |transfer| Self::contains_address(addresses, &transfer.from) || Self::contains_address(addresses, &transfer.to))
    }

    fn project_asset_transfer(&self, metadata: TransactionAssetTransfersMetadata, addresses: &[String]) -> Option<Self> {
        let transfers = Self::moving_value(TransactionAssetTransfer::combine(Self::asset_transfers_for(metadata, addresses)));
        if transfers.len() > 1 && (Self::contains_address(addresses, &self.from) || Self::contains_address(addresses, &self.to)) {
            return None;
        }
        if self.transaction_type == TransactionType::SmartContractCall
            && let Some((wallet, swap)) = Self::asset_swap(&transfers, addresses)
        {
            return Some(Self {
                asset_id: swap.from_asset.clone(),
                direction: TransactionDirection::SelfTransfer,
                from: wallet.clone(),
                to: wallet,
                transaction_type: TransactionType::Swap,
                value: swap.from_value.clone(),
                metadata: serde_json::to_value(swap).ok(),
                ..self.clone()
            });
        }
        let (transfer, metadata) = TransactionAssetTransfersMetadata::first_with_metadata(transfers)?;

        Some(Self {
            asset_id: transfer.asset_id,
            direction: TransactionDirection::from_parties(&transfer.from, &transfer.to, addresses),
            from: transfer.from,
            to: transfer.to,
            transaction_type: TransactionType::Transfer,
            value: transfer.value,
            metadata,
            ..self.clone()
        })
    }

    fn moving_value(transfers: Vec<TransactionAssetTransfer>) -> Vec<TransactionAssetTransfer> {
        let moves_value = transfers.iter().any(|transfer| transfer.value != BigUint::ZERO);
        transfers.into_iter().filter(|transfer| !moves_value || transfer.value != BigUint::ZERO).collect()
    }

    fn asset_swap(transfers: &[TransactionAssetTransfer], addresses: &[String]) -> Option<(String, TransactionSwapMetadata)> {
        let legs = |direction: TransactionDirection| transfers.iter().filter(|transfer| TransactionDirection::from_parties(&transfer.from, &transfer.to, addresses) == direction).collect::<Vec<_>>();
        match (legs(TransactionDirection::Outgoing).as_slice(), legs(TransactionDirection::Incoming).as_slice()) {
            ([sent], [received]) if sent.asset_id != received.asset_id => Some((
                sent.from.clone(),
                TransactionSwapMetadata::from_provider_id(sent.asset_id.clone(), sent.value.clone(), received.asset_id.clone(), received.value.clone(), None),
            )),
            _ => None,
        }
    }

    fn utxo_calculate_value(values: &[TransactionUtxoInput], addresses: &HashSet<String>) -> BigUint {
        values.iter().filter(|x| addresses.contains(&x.address)).map(|x| &x.value).sum()
    }

    pub fn swap_metadata(&self) -> Option<TransactionSwapMetadata> {
        self.metadata.as_ref().and_then(|value| TransactionSwapMetadata::deserialize(value).ok())
    }

    pub fn perpetual_metadata(&self) -> Option<TransactionPerpetualMetadata> {
        self.metadata.as_ref().and_then(|value| TransactionPerpetualMetadata::deserialize(value).ok())
    }

    pub fn payment_metadata(&self) -> Option<TransactionPaymentMetadata> {
        self.metadata.as_ref().and_then(|value| TransactionPaymentMetadata::deserialize(value).ok())
    }

    pub fn asset_transfers_metadata(&self) -> Option<TransactionAssetTransfersMetadata> {
        self.metadata.as_ref().and_then(|value| TransactionAssetTransfersMetadata::deserialize(value).ok())
    }

    pub fn nft_asset_id(&self) -> Option<NFTAssetId> {
        if self.transaction_type != TransactionType::TransferNFT {
            return None;
        }
        self.metadata.as_ref().and_then(|value| TransactionNFTTransferMetadata::deserialize(value).ok()).map(|metadata| metadata.asset_id)
    }

    pub fn asset_ids(&self) -> Vec<AssetId> {
        let mut asset_ids = match self.transaction_type {
            TransactionType::Transfer
            | TransactionType::TokenApproval
            | TransactionType::StakeDelegate
            | TransactionType::StakeUndelegate
            | TransactionType::StakeRewards
            | TransactionType::StakeRedelegate
            | TransactionType::StakeWithdraw
            | TransactionType::StakeFreeze
            | TransactionType::StakeUnfreeze
            | TransactionType::AssetActivation
            | TransactionType::TransferNFT
            | TransactionType::SmartContractCall
            | TransactionType::PerpetualOpenPosition
            | TransactionType::PerpetualClosePosition
            | TransactionType::PerpetualModifyPosition
            | TransactionType::EarnDeposit
            | TransactionType::EarnWithdraw => vec![self.asset_id.clone()],
            TransactionType::Swap => self
                .swap_metadata()
                .map(|metadata| [Some(metadata.from_asset), Some(metadata.to_asset), metadata.referral_fee.map(|fee| fee.asset_id)].into_iter().flatten().collect())
                .unwrap_or_else(|| vec![self.asset_id.clone()]),
        };
        if let Some(metadata) = self.asset_transfers_metadata() {
            asset_ids.extend(metadata.asset_transfers.into_iter().map(|transfer| transfer.asset_id));
        }
        asset_ids.into_iter().collect::<HashSet<_>>().into_iter().collect()
    }

    pub fn associated_asset_ids(&self) -> Vec<AssetId> {
        self.asset_ids().into_iter().chain([self.asset_id.clone(), self.fee_asset_id.clone()]).collect::<HashSet<_>>().into_iter().collect()
    }

    pub fn balance_changes(&self, address: &str) -> Vec<AssetBalanceChange> {
        if !self.state.is_completed() {
            return vec![];
        }
        let unchanged = self
            .assets_addresses()
            .into_iter()
            .filter(|asset_address| asset_address.address == address)
            .map(|asset_address| (asset_address.asset_id, BigInt::ZERO));
        let moved = self.balance_transfers().into_iter().flat_map(|transfer| {
            let value = BigInt::from(transfer.value);
            let sent = (transfer.from == address).then(|| (transfer.asset_id.clone(), -value.clone()));
            let received = (transfer.to == address).then_some((transfer.asset_id, value));
            sent.into_iter().chain(received)
        });
        AssetBalanceChange::combine(unchanged.chain(moved).map(|(asset_id, value)| AssetBalanceChange {
            asset_id,
            value,
            created_at: self.created_at,
        }))
    }

    fn balance_transfers(&self) -> Vec<TransactionAssetTransfer> {
        let transfer = |asset_id: &AssetId, from: &str, to: &str, value: &BigUint| TransactionAssetTransfer {
            asset_id: asset_id.clone(),
            from: from.to_string(),
            to: to.to_string(),
            value: value.clone(),
        };
        if self.asset_id.chain.is_utxo() {
            let inputs = self.utxo_inputs.iter().flatten().map(|input| transfer(&self.asset_id, &input.address, "", &input.value));
            let outputs = self.utxo_outputs.iter().flatten().map(|output| transfer(&self.asset_id, "", &output.address, &output.value));
            return inputs.chain(outputs).collect();
        }
        let fee = transfer(&self.fee_asset_id, &self.from, "", &self.fee);
        if self.state != TransactionState::Confirmed {
            return vec![fee];
        }
        let mut transfers = match self.transaction_type {
            TransactionType::Transfer | TransactionType::SmartContractCall => {
                let transfers = self.asset_transfers_metadata().map(|metadata| metadata.asset_transfers).unwrap_or_default();
                match transfers.iter().any(|transfer| transfer.asset_id == self.asset_id) {
                    true => transfers,
                    false => [transfers, vec![transfer(&self.asset_id, &self.from, &self.to, &self.value)]].concat(),
                }
            }
            TransactionType::Swap => self
                .swap_metadata()
                .map(|metadata| vec![transfer(&metadata.from_asset, &self.from, "", &metadata.from_value), transfer(&metadata.to_asset, "", &self.from, &metadata.to_value)])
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
        };
        transfers.push(fee);
        transfers
    }

    pub fn assets_addresses(&self) -> Vec<AssetAddress> {
        if self.state.is_failed() {
            let senders = self.addresses().into_iter().filter(|address| self.is_sent(address.clone())).collect::<Vec<_>>();
            return self
                .asset_ids()
                .into_iter()
                .flat_map(|asset_id| senders.iter().map(move |sender| AssetAddress::new(asset_id.clone(), sender.clone(), None)))
                .collect();
        }
        if let Some(metadata) = self.asset_transfers_metadata() {
            return metadata
                .asset_transfers
                .into_iter()
                .flat_map(|transfer| [AssetAddress::new(transfer.asset_id.clone(), transfer.from, None), AssetAddress::new(transfer.asset_id, transfer.to, None)])
                .collect::<HashSet<_>>()
                .into_iter()
                .collect();
        }

        match self.transaction_type {
            TransactionType::Transfer
            | TransactionType::TransferNFT
            | TransactionType::StakeDelegate
            | TransactionType::StakeUndelegate
            | TransactionType::StakeRewards
            | TransactionType::StakeRedelegate
            | TransactionType::StakeWithdraw
            | TransactionType::StakeFreeze
            | TransactionType::StakeUnfreeze
            | TransactionType::AssetActivation
            | TransactionType::SmartContractCall
            | TransactionType::PerpetualOpenPosition
            | TransactionType::PerpetualClosePosition
            | TransactionType::PerpetualModifyPosition
            | TransactionType::EarnDeposit
            | TransactionType::EarnWithdraw => self.addresses().into_iter().map(|x| AssetAddress::new(self.asset_id.clone(), x, None)).collect::<HashSet<_>>().into_iter().collect(),
            TransactionType::TokenApproval => vec![AssetAddress::new(self.asset_id.clone(), self.from.clone(), None)],
            TransactionType::Swap => self
                .swap_metadata()
                .map(|metadata| vec![AssetAddress::new(metadata.from_asset, self.from.clone(), None), AssetAddress::new(metadata.to_asset, self.to.clone(), None)])
                .unwrap_or_default(),
        }
    }

    pub fn assets_addresses_with_fee(&self) -> Vec<AssetAddress> {
        [self.assets_addresses(), vec![AssetAddress::new(self.fee_asset_id.clone(), self.from.clone(), None)]]
            .concat()
            .into_iter()
            .collect::<HashSet<_>>()
            .into_iter()
            .collect()
    }

    pub fn without_utxo(self) -> Self {
        Self {
            utxo_inputs: None,
            utxo_outputs: None,
            ..self
        }
    }

    pub fn with_data(self, data: Option<String>) -> Self {
        Self { data, ..self }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    use crate::{Asset, Chain, SwapProvider, TransactionUtxoInput, transaction_metadata_types::TransactionAssetTransfer};

    #[test]
    fn test_asset_ids_transfer() {
        assert_eq!(Transaction::mock().asset_ids().len(), 1);

        let transaction = Transaction {
            asset_id: Asset::mock_ethereum_usdc().id,
            ..Transaction::mock()
        };
        assert_eq!(transaction.asset_ids().len(), 1);
    }

    #[test]
    fn test_asset_ids_swap() {
        let transaction = Transaction {
            transaction_type: TransactionType::Swap,
            metadata: Some(serde_json::to_value(TransactionSwapMetadata::new(Asset::mock_eth().id, BigUint::from(1u64), Asset::mock_eth().id, BigUint::from(1u64), SwapProvider::UniswapV3)).unwrap()),
            ..Transaction::mock()
        };
        assert_eq!(transaction.asset_ids().len(), 1);

        let transaction = Transaction {
            transaction_type: TransactionType::Swap,
            metadata: Some(
                serde_json::to_value(TransactionSwapMetadata::new(
                    Asset::mock_ethereum_usdc().id,
                    BigUint::from(1u64),
                    Asset::mock_erc20().id,
                    BigUint::from(1u64),
                    SwapProvider::UniswapV3,
                ))
                .unwrap(),
            ),
            ..Transaction::mock()
        };
        assert_eq!(transaction.asset_ids().len(), 2);
    }

    #[test]
    fn test_asset_ids_incomplete_swap_uses_primary_asset() {
        let transaction = Transaction {
            transaction_type: TransactionType::Swap,
            metadata: None,
            ..Transaction::mock()
        };

        assert_eq!(transaction.asset_ids(), vec![transaction.asset_id]);
    }

    #[test]
    fn test_asset_ids_include_the_transfers_the_metadata_carries() {
        let transaction = Transaction {
            metadata: Some(serde_json::json!({
                "assetTransfers": [
                    { "assetId": "solana", "from": "0xfrom", "to": "0xto", "value": "1" }
                ]
            })),
            ..Transaction::mock()
        };

        let asset_ids = transaction.asset_ids();

        assert_eq!(asset_ids.len(), 2, "a multi-token transfer lists under every asset it moved");
        assert!(asset_ids.contains(&AssetId::from_chain(Chain::Solana)));
    }

    #[test]
    fn test_assets_addresses_transfer() {
        assert_eq!(Transaction::mock().assets_addresses().len(), 2);

        let transaction = Transaction {
            asset_id: Asset::mock_ethereum_usdc().id,
            ..Transaction::mock()
        };
        assert_eq!(transaction.assets_addresses().len(), 2);
        assert!(transaction.assets_addresses().iter().any(|a| a.asset_id == Asset::mock_ethereum_usdc().id && a.address == "0xfrom"));
        assert!(transaction.assets_addresses().iter().any(|a| a.asset_id == Asset::mock_ethereum_usdc().id && a.address == "0xto"));

        assert_eq!(Transaction::mock().assets_addresses_with_fee().len(), 2);
        assert_eq!(transaction.assets_addresses_with_fee().len(), 3);
        assert!(transaction.assets_addresses_with_fee().iter().any(|a| a.asset_id == Asset::mock_eth().id && a.address == "0xfrom"));
        assert!(transaction.assets_addresses_with_fee().iter().any(|a| a.asset_id == Asset::mock_ethereum_usdc().id && a.address == "0xfrom"));
        assert!(transaction.assets_addresses_with_fee().iter().any(|a| a.asset_id == Asset::mock_ethereum_usdc().id && a.address == "0xto"));
    }

    #[test]
    fn test_assets_addresses_swap() {
        let transaction = Transaction {
            transaction_type: TransactionType::Swap,
            from: "0xsame".to_string(),
            to: "0xsame".to_string(),
            metadata: Some(
                serde_json::to_value(TransactionSwapMetadata::new(
                    Asset::mock_ethereum_usdc().id,
                    BigUint::from(1u64),
                    Asset::mock_erc20().id,
                    BigUint::from(1u64),
                    SwapProvider::UniswapV3,
                ))
                .unwrap(),
            ),
            ..Transaction::mock()
        };
        assert_eq!(transaction.assets_addresses().len(), 2);
        assert_eq!(transaction.assets_addresses_with_fee().len(), 3);
    }

    #[test]
    fn test_assets_addresses_token_approval_uses_owner() {
        let transaction = Transaction {
            asset_id: Asset::mock_ethereum_usdc().id,
            from: "0xowner".to_string(),
            to: "0xspender".to_string(),
            transaction_type: TransactionType::TokenApproval,
            ..Transaction::mock()
        };

        let addresses = transaction.assets_addresses();

        assert_eq!(addresses, vec![AssetAddress::new(Asset::mock_ethereum_usdc().id, "0xowner".to_string(), None)]);
    }

    #[test]
    fn test_assets_addresses_links_both_participants() {
        for transaction_type in [TransactionType::StakeDelegate, TransactionType::StakeRewards, TransactionType::SmartContractCall, TransactionType::EarnDeposit] {
            let transaction = Transaction {
                from: "0xowner".to_string(),
                to: "0xcounterparty".to_string(),
                transaction_type,
                ..Transaction::mock()
            };

            let addresses: HashSet<String> = transaction.assets_addresses().into_iter().map(|address| address.address).collect();

            assert_eq!(addresses, HashSet::from(["0xowner".to_string(), "0xcounterparty".to_string()]));
        }
    }

    #[test]
    fn test_failed_transaction_is_listed_only_by_the_sender() {
        let transfer = |asset_id: AssetId, to: &str| TransactionAssetTransfer {
            asset_id,
            from: "0xfrom".to_string(),
            to: to.to_string(),
            value: BigUint::from(1u32),
        };
        let batch = Transaction::mock_with_asset_transfers(vec![transfer(Asset::mock_eth().id, "0xfirst"), transfer(Asset::mock_ethereum_usdc().id, "0xsecond")]);

        let utxo = Transaction::mock_utxo(
            vec![TransactionUtxoInput::new("0xfrom".to_string(), BigUint::from(2u32))],
            vec![TransactionUtxoInput::new("0xto".to_string(), BigUint::from(1u32))],
        );

        let swap = Transaction {
            from: "0xfrom".to_string(),
            ..Transaction::mock_swap()
        };

        for transaction in [Transaction::mock(), swap, batch, utxo] {
            for state in [TransactionState::Failed, TransactionState::Reverted] {
                let failed = Transaction { state, ..transaction.clone() };
                let listed = failed.assets_addresses().into_iter().map(|address| (address.asset_id, address.address)).collect::<HashSet<_>>();

                assert_eq!(listed, transaction.asset_ids().into_iter().map(|asset_id| (asset_id, "0xfrom".to_string())).collect());
                assert_eq!(failed.addresses(), transaction.addresses());
            }
        }
    }

    #[test]
    fn test_finalize_incoming_utxo() {
        let transaction = Transaction::mock_utxo(
            vec![TransactionUtxoInput::new("sender".into(), 50_000u32.into())],
            vec![TransactionUtxoInput::new("user".into(), 40_000u32.into()), TransactionUtxoInput::new("change".into(), 9_000u32.into())],
        )
        .finalize(vec!["user".to_string()]);

        assert_eq!((transaction.from.as_str(), transaction.to.as_str(), transaction.value.to_string().as_str()), ("sender", "user", "40000"));
        assert_eq!(transaction.direction, TransactionDirection::Incoming);
    }

    #[test]
    fn test_finalize_outgoing_utxo() {
        let transaction = Transaction::mock_utxo(
            vec![TransactionUtxoInput::new("user".into(), 50_000u32.into())],
            vec![TransactionUtxoInput::new("recipient".into(), 40_000u32.into()), TransactionUtxoInput::new("user".into(), 9_000u32.into())],
        )
        .finalize(vec!["user".to_string()]);

        assert_eq!((transaction.from.as_str(), transaction.to.as_str(), transaction.value.to_string().as_str()), ("user", "recipient", "40000"));
        assert_eq!(transaction.direction, TransactionDirection::Outgoing);
    }

    #[test]
    fn test_finalize_self_transfer_utxo() {
        let transaction = Transaction::mock_utxo(
            vec![TransactionUtxoInput::new("user".into(), 50_000u32.into())],
            vec![TransactionUtxoInput::new("user".into(), 40_000u32.into()), TransactionUtxoInput::new("user".into(), 9_000u32.into())],
        )
        .finalize(vec!["user".to_string()]);

        assert_eq!((transaction.from.as_str(), transaction.to.as_str(), transaction.value.to_string().as_str()), ("user", "user", "49000"));
        assert_eq!(transaction.direction, TransactionDirection::SelfTransfer);
    }

    #[test]
    fn test_finalize_non_utxo_direction() {
        let original = Transaction::mock();
        let outgoing = original.finalize(vec!["0xFROM".to_string()]);
        assert_eq!(outgoing.direction, TransactionDirection::Outgoing);
        assert_eq!((outgoing.from.as_str(), outgoing.to.as_str(), outgoing.value), ("0xfrom", "0xto", original.value.clone()));

        assert_eq!(original.finalize(vec!["0xTO".to_string()]).direction, TransactionDirection::Incoming);
        assert_eq!(original.finalize(vec!["0xfrom".to_string(), "0xto".to_string()]).direction, TransactionDirection::SelfTransfer);
        assert_eq!(original.finalize(vec![]).direction, original.direction);

        let sweep = Transaction {
            from: "0x54914A963c4197172130C26D496a367bD6609D88".to_string(),
            to: "0x0D9DAB1A248f63B0a48965bA8435e4de7497a3dC".to_string(),
            ..Transaction::mock()
        };
        assert_eq!(sweep.finalize(vec!["0x0d9dab1a248f63b0a48965ba8435e4de7497a3dc".to_string()]).direction, TransactionDirection::Incoming);
    }

    #[test]
    fn test_asset_transfer_metadata() {
        let usdc = Asset::mock_ethereum_usdc().id;
        let original = Transaction {
            transaction_type: TransactionType::SmartContractCall,
            ..Transaction::mock_with_asset_transfers(vec![
                TransactionAssetTransfer {
                    asset_id: usdc.clone(),
                    from: "0xContract".to_string(),
                    to: "0xUser".to_string(),
                    value: BigUint::from(10u8),
                },
                TransactionAssetTransfer {
                    asset_id: usdc.clone(),
                    from: "0xContract".to_string(),
                    to: "0xOther".to_string(),
                    value: BigUint::from(20u8),
                },
            ])
        };

        assert_eq!(original.asset_ids().into_iter().collect::<HashSet<_>>(), HashSet::from([Asset::mock().id, usdc.clone()]));
        assert_eq!(original.assets_addresses().len(), 3);
        let serialized = serde_json::to_string(&original).unwrap();
        let deserialized: Transaction = serde_json::from_str(&serialized).unwrap();
        assert_eq!(deserialized.asset_transfers_metadata(), original.asset_transfers_metadata());

        let incoming = original.finalize(vec!["0xuser".to_string()]);
        assert_eq!(incoming.transaction_type, TransactionType::Transfer);
        assert_eq!(incoming.asset_id, usdc);
        assert_eq!(incoming.from, "0xContract");
        assert_eq!(incoming.to, "0xUser");
        assert_eq!(incoming.value, BigUint::from(10u32));
        assert_eq!(incoming.direction, TransactionDirection::Incoming);
        assert_eq!(incoming.metadata, None);

        let wallet = original.finalize(vec!["0xUser".to_string(), "0xOther".to_string()]);
        assert_eq!(
            (wallet.transaction_type, wallet.from.as_str(), wallet.to.as_str(), wallet.value, wallet.direction),
            (TransactionType::Transfer, "0xContract", "0xUser", BigUint::from(10u8), TransactionDirection::Incoming)
        );
        assert_eq!(wallet.metadata, original.metadata);
    }

    #[test]
    fn test_finalize_batch_shows_only_wallet_transfers() {
        let usdc = Asset::mock_ethereum_usdc().id;
        let transfer = |from: &str, to: &str, value: u8| TransactionAssetTransfer {
            asset_id: usdc.clone(),
            from: from.to_string(),
            to: to.to_string(),
            value: BigUint::from(value),
        };
        let batch = |asset_transfers: Vec<TransactionAssetTransfer>| Transaction {
            asset_id: usdc.clone(),
            from: asset_transfers[0].from.clone(),
            to: asset_transfers[0].to.clone(),
            value: asset_transfers[0].value.clone(),
            ..Transaction::mock_with_asset_transfers(asset_transfers)
        };
        let user = vec!["0xUser".to_string()];

        let repeated = batch(vec![transfer("0xSender", "0xOther", 200), transfer("0xSender", "0xUser", 1), transfer("0xSender", "0xUser", 1)]).finalize(user.clone());
        assert_eq!(
            (repeated.from.as_str(), repeated.to.as_str(), repeated.value, repeated.direction, repeated.metadata),
            ("0xSender", "0xUser", BigUint::from(2u8), TransactionDirection::Incoming, None)
        );

        let senders = batch(vec![transfer("0xSender", "0xOther", 200), transfer("0xSender", "0xUser", 1), transfer("0xSecond", "0xUser", 1)])
            .with_asset_transfers_for(&user)
            .finalize(user.clone());
        assert_eq!(senders.asset_transfers_metadata().unwrap().asset_transfers, vec![transfer("0xSender", "0xUser", 1), transfer("0xSecond", "0xUser", 1)]);
        assert_eq!(
            (senders.from.as_str(), senders.to.as_str(), senders.value, senders.direction),
            ("0xSender", "0xUser", BigUint::from(1u8), TransactionDirection::Incoming)
        );

        let sent = batch(vec![transfer("0xUser", "0xOther", 200), transfer("0xUser", "0xSecond", 1)]);
        assert_eq!(sent.finalize(user), sent);
    }

    #[test]
    fn test_finalize_batch_swap() {
        let (usdc, eth, pool_share) = (Asset::mock_ethereum_usdc().id, Asset::mock().id, AssetId::from_token(Chain::Ethereum, "0xPoolShare"));
        let transfer = |asset_id: &AssetId, from: &str, to: &str, value: u8| TransactionAssetTransfer {
            asset_id: asset_id.clone(),
            from: from.to_string(),
            to: to.to_string(),
            value: BigUint::from(value),
        };
        let batch = |transaction_type: TransactionType, transfers: Vec<TransactionAssetTransfer>| {
            let foreign = transfer(&usdc, "0xOther", "0xSolver", 200);
            Transaction {
                transaction_type,
                asset_id: foreign.asset_id.clone(),
                from: foreign.from.clone(),
                to: foreign.to.clone(),
                value: foreign.value.clone(),
                ..Transaction::mock_with_asset_transfers([vec![foreign], transfers].concat())
            }
            .finalize(vec!["0xUser".to_string()])
        };
        let finalize = |transfers: Vec<TransactionAssetTransfer>| batch(TransactionType::SmartContractCall, transfers);
        let summary = |transaction: Transaction| (transaction.transaction_type, transaction.asset_id, transaction.from, transaction.to, transaction.value, transaction.direction);
        let sent = |to: &str| (TransactionType::Transfer, usdc.clone(), "0xUser".to_string(), to.to_string(), BigUint::from(5u8), TransactionDirection::Outgoing);

        let swap = finalize(vec![transfer(&usdc, "0xUser", "0xSolver", 5), transfer(&eth, "0xSolver", "0xUser", 3)]);
        assert_eq!(swap.swap_metadata(), Some(TransactionSwapMetadata::from_provider_id(usdc.clone(), BigUint::from(5u8), eth.clone(), BigUint::from(3u8), None)));
        assert_eq!(
            summary(swap),
            (TransactionType::Swap, usdc.clone(), "0xUser".to_string(), "0xUser".to_string(), BigUint::from(5u8), TransactionDirection::SelfTransfer)
        );

        let zero_payout = finalize(vec![transfer(&eth, "0xSolver", "0xUser", 0), transfer(&usdc, "0xUser", "0xSolver", 5)]);
        assert_eq!(summary(zero_payout), sent("0xSolver"));

        let refund = finalize(vec![transfer(&usdc, "0xUser", "0xSolver", 5), transfer(&usdc, "0xSolver", "0xUser", 2)]);
        assert_eq!(summary(refund), sent("0xSolver"));

        let liquidity = finalize(vec![transfer(&usdc, "0xUser", "0xPool", 5), transfer(&eth, "0xUser", "0xPool", 4), transfer(&pool_share, "0xPool", "0xUser", 1)]);
        assert_eq!(summary(liquidity), sent("0xPool"));

        let split_payout = finalize(vec![transfer(&usdc, "0xUser", "0xSolver", 5), transfer(&eth, "0xSolver", "0xUser", 3), transfer(&pool_share, "0xSolver", "0xUser", 1)]);
        assert_eq!(summary(split_payout), sent("0xSolver"));

        let transfer_batch = batch(TransactionType::Transfer, vec![transfer(&usdc, "0xUser", "0xSolver", 5), transfer(&eth, "0xSolver", "0xUser", 3)]);
        assert_eq!(summary(transfer_batch), sent("0xSolver"));

        let only_zero = finalize(vec![transfer(&eth, "0xSolver", "0xUser", 0)]);
        assert_eq!(
            summary(only_zero),
            (TransactionType::Transfer, eth.clone(), "0xSolver".to_string(), "0xUser".to_string(), BigUint::ZERO, TransactionDirection::Incoming)
        );
    }

    #[test]
    fn test_with_asset_transfers_for() {
        let transfer = |to: &str| TransactionAssetTransfer {
            asset_id: Asset::mock_ethereum_usdc().id,
            from: "0xExchange".to_string(),
            to: to.to_string(),
            value: BigUint::from(10u8),
        };
        let original = Transaction::mock_with_asset_transfers(vec![transfer("0xUser"), transfer("0xOther"), transfer("0xSecond")]);
        let user_transfers = |transaction: Transaction| transaction.asset_transfers_metadata().map(|metadata| metadata.asset_transfers);

        assert_eq!(
            user_transfers(original.clone().with_asset_transfers_for(&["0xuser".to_string(), "0xSecond".to_string()])),
            Some(vec![transfer("0xUser"), transfer("0xSecond")])
        );
        assert_eq!(user_transfers(original.clone().with_asset_transfers_for(&["0xexchange".to_string()])), user_transfers(original.clone()));
        assert_eq!(original.with_asset_transfers_for(&["0xUnknown".to_string()]).metadata, None);
        let single = Transaction::mock();
        assert_eq!(single.clone().with_asset_transfers_for(&["0xUser".to_string()]), single);
    }

    #[test]
    fn test_transaction_json_keeps_value_and_fee_as_decimal_strings() {
        let transaction = Transaction::new(
            "hash".to_string(),
            AssetId::from_chain(Chain::Ethereum),
            "from".to_string(),
            "to".to_string(),
            None,
            TransactionType::Transfer,
            TransactionState::Confirmed,
            BigUint::from(21_000u32),
            AssetId::from_chain(Chain::Ethereum),
            BigUint::from(1_000_000_000_000_000_000u64),
            None,
            None,
            DateTime::now(),
        );
        let json = serde_json::to_value(&transaction).unwrap();

        assert_eq!(json["fee"], serde_json::json!("21000"));
        assert_eq!(json["value"], serde_json::json!("1000000000000000000"));
        assert_eq!(serde_json::from_value::<Transaction>(json).unwrap().value, transaction.value);
    }

    #[test]
    fn test_balance_changes() {
        let (wallet, other) = ("wallet", "other");
        let coin = AssetId::from_chain(Chain::Ethereum);
        let usdc = AssetId::from_token(Chain::Ethereum, "usdc");
        let bitcoin = AssetId::from_chain(Chain::Bitcoin);
        let transaction = |asset_id: &AssetId, transaction_type: TransactionType, from: &str, to: &str| Transaction {
            from: from.to_string(),
            to: to.to_string(),
            fee: BigUint::from(2u8),
            fee_asset_id: coin.clone(),
            ..Transaction::mock_with_params(asset_id.clone(), transaction_type, BigUint::from(100u8))
        };
        let changes = |transaction: Transaction| {
            let changes = transaction.balance_changes(wallet);
            assert!(changes.iter().all(|change| change.created_at == transaction.created_at));
            changes.into_iter().map(|change| (change.asset_id, change.value)).collect::<HashMap<_, _>>()
        };
        let expected = |changes: &[(&AssetId, i32)]| changes.iter().map(|(asset_id, value)| ((*asset_id).clone(), BigInt::from(*value))).collect::<HashMap<_, _>>();
        let sent = transaction(&usdc, TransactionType::Transfer, wallet, other);

        assert_eq!(changes(sent.clone()), expected(&[(&usdc, -100), (&coin, -2)]));
        assert_eq!(changes(transaction(&usdc, TransactionType::Transfer, other, wallet)), expected(&[(&usdc, 100)]));
        assert_eq!(changes(transaction(&coin, TransactionType::Transfer, wallet, wallet)), expected(&[(&coin, -2)]));
        assert_eq!(changes(transaction(&coin, TransactionType::StakeDelegate, wallet, other)), expected(&[(&coin, -2)]), "staked funds still belong to the wallet");
        assert_eq!(changes(transaction(&usdc, TransactionType::TokenApproval, wallet, other)), expected(&[(&usdc, 0), (&coin, -2)]), "an approval moves nothing");

        let with_state = |state| Transaction { state, ..sent.clone() };
        assert_eq!(changes(with_state(TransactionState::Pending)), expected(&[]));
        assert_eq!(changes(with_state(TransactionState::Reverted)), expected(&[(&usdc, 0), (&coin, -2)]), "a reverted transaction costs its fee");
        assert_eq!(changes(with_state(TransactionState::Refunded)), expected(&[(&usdc, 0), (&coin, -2)]));

        let swap = TransactionSwapMetadata::new(usdc.clone(), BigUint::from(100u8), bitcoin.clone(), BigUint::from(7u8), SwapProvider::Thorchain);
        let swap = Transaction {
            metadata: serde_json::to_value(swap).ok(),
            ..transaction(&usdc, TransactionType::Swap, wallet, "vault")
        };
        assert_eq!(changes(swap), expected(&[(&usdc, -100), (&bitcoin, 7), (&coin, -2)]), "the sender receives what a cross-chain swap pays out");

        let received = TransactionAssetTransfer {
            asset_id: usdc.clone(),
            from: other.to_string(),
            to: wallet.to_string(),
            value: BigUint::from(30u8),
        };
        let call = Transaction {
            metadata: Transaction::mock_with_asset_transfers(vec![received]).metadata,
            ..transaction(&coin, TransactionType::SmartContractCall, wallet, other)
        };
        assert_eq!(changes(call), expected(&[(&usdc, 30), (&coin, -102)]), "a contract call moves its tokens and its coin");
    }

    #[test]
    fn test_balance_changes_of_utxo_transaction() {
        let output = |address: &str, value: u32| TransactionUtxoInput::new(address.to_string(), BigUint::from(value));
        let transaction = Transaction::mock_utxo(vec![output("wallet", 60), output("wallet", 50)], vec![output("other", 70), output("wallet", 38)]);

        let values = |address: &str| transaction.balance_changes(address).into_iter().map(|change| change.value).collect::<Vec<_>>();
        assert_eq!(values("wallet"), vec![BigInt::from(-72)], "the inputs minus the change include the fee");
        assert_eq!(values("other"), vec![BigInt::from(70)]);
    }
}
