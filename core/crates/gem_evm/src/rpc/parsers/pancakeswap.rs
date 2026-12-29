use std::collections::HashMap;

use num_bigint::{BigInt, BigUint};

use crate::{ethereum_address_checksum, rpc::transaction_payload::Erc20TransferPayload, uniswap::deployment::v3::get_pancakeswap_router_deployment_by_chain};
use primitives::{AssetId, SwapProvider, Transaction as PrimitivesTransaction, TransactionSwapMetadata, contract_constants::PANCAKESWAP_INFINITY_UNIVERSAL_ROUTER_CONTRACT, decode_hex};

use super::{ParseContext, ParseContextExt, TransactionParser, referral_fee_from_transfers, universal_router::decode_execute_swap};

pub struct PancakeSwapParser;

impl TransactionParser<ParseContext<'_>, PrimitivesTransaction> for PancakeSwapParser {
    fn matches(&self, context: &ParseContext<'_>) -> bool {
        context.is_to(PANCAKESWAP_INFINITY_UNIVERSAL_ROUTER_CONTRACT) || get_pancakeswap_router_deployment_by_chain(context.metadata.chain).is_some_and(|deployment| context.is_to(deployment.universal_router))
    }

    fn parse(&self, context: &ParseContext<'_>) -> Option<PrimitivesTransaction> {
        let metadata = match Self::try_map_transfer_swap(context) {
            Some(metadata) => metadata.with_referral_fee(referral_fee_from_transfers(*context.metadata.chain, context.metadata.receipt)),
            None => Self::try_map_command_swap(context)?,
        };
        context.make_swap_transaction(&context.transaction.from, &context.transaction.from, &metadata)
    }
}

impl PancakeSwapParser {
    fn try_map_command_swap(context: &ParseContext<'_>) -> Option<TransactionSwapMetadata> {
        let input_bytes = decode_hex(&context.transaction.input).ok()?;
        decode_execute_swap(context.metadata.chain, SwapProvider::PancakeswapV3, &context.transaction.from, &input_bytes, context.metadata.receipt)
    }

    fn try_map_transfer_swap(context: &ParseContext<'_>) -> Option<TransactionSwapMetadata> {
        let from = ethereum_address_checksum(&context.transaction.from).ok()?;
        let net_by_token = Self::net_erc20_transfers(&from, context);

        let outgoing: Vec<_> = net_by_token.iter().filter(|(_, v)| **v < BigInt::from(0)).collect();
        let incoming: Vec<_> = net_by_token.iter().filter(|(_, v)| **v > BigInt::from(0)).collect();
        let has_native_value = context.transaction.value > BigUint::from(0u8);

        match (has_native_value, outgoing.as_slice(), incoming.as_slice()) {
            (_, [(out_token, out_value)], [(in_token, in_value)]) if out_token != in_token => Some(TransactionSwapMetadata::new(
                AssetId::from_token(*context.metadata.chain, out_token),
                (-(*out_value).clone()).magnitude().clone(),
                AssetId::from_token(*context.metadata.chain, in_token),
                (*in_value).magnitude().clone(),
                SwapProvider::PancakeswapV3,
            )),
            (true, [], [(in_token, in_value)]) => Some(TransactionSwapMetadata::new(
                AssetId::from_chain(*context.metadata.chain),
                context.transaction.value.clone(),
                AssetId::from_token(*context.metadata.chain, in_token),
                (*in_value).magnitude().clone(),
                SwapProvider::PancakeswapV3,
            )),
            _ => None,
        }
    }

    fn net_erc20_transfers(user: &str, context: &ParseContext<'_>) -> HashMap<String, BigInt> {
        let mut net_by_token: HashMap<String, BigInt> = HashMap::new();

        for transfer in context.metadata.receipt.logs.iter().filter_map(Erc20TransferPayload::from_log) {
            let value = BigInt::from(transfer.value);
            if transfer.from == user {
                *net_by_token.entry(transfer.contract_address.clone()).or_default() -= value.clone();
            }
            if transfer.to == user {
                *net_by_token.entry(transfer.contract_address).or_default() += value;
            }
        }

        net_by_token
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rpc::model::{Transaction, TransactionReceipt};
    use crate::rpc::parsers::ProtocolParsers;
    use primitives::{Chain, DateTime, SwapProvider, TransactionState, TransactionType, testkit::json_rpc::load_json_rpc_result};

    fn map_transaction(chain: &Chain, transaction: &Transaction, receipt: &TransactionReceipt) -> PrimitivesTransaction {
        ProtocolParsers::map_transaction(chain, transaction, receipt, DateTime::from_timestamp(1744602456)).unwrap()
    }

    #[test]
    fn test_map_pancakeswap_infinity_swap() {
        let transaction = load_json_rpc_result::<Transaction>(include_str!("../../../testdata/pancakeswap_infinity_swap_tx.json"));
        let receipt = load_json_rpc_result::<TransactionReceipt>(include_str!("../../../testdata/pancakeswap_infinity_swap_tx_receipt.json"));
        let swap_transaction = map_transaction(&Chain::SmartChain, &transaction, &receipt);

        assert_eq!(swap_transaction.transaction_type, TransactionType::Swap);
        assert_eq!(
            swap_transaction.swap_metadata().unwrap(),
            TransactionSwapMetadata::new(
                AssetId::from_token(Chain::SmartChain, "0x55d398326f99059fF775485246999027B3197955"),
                BigUint::from(43_491_307_334_181_099_832u128),
                AssetId::from_token(Chain::SmartChain, "0xC19D38925F9F645337B1D1f37bAf3C0647A48E50"),
                BigUint::from(4_016_200_009_983_766_941_923u128),
                SwapProvider::PancakeswapV3,
            )
        );
    }

    #[test]
    fn test_map_pancakeswap_token_to_token_swap() {
        let transaction = load_json_rpc_result::<Transaction>(include_str!("../../../testdata/pancakeswap_bsc_swap_tx.json"));
        let receipt = load_json_rpc_result::<TransactionReceipt>(include_str!("../../../testdata/pancakeswap_bsc_swap_tx_receipt.json"));

        let swap_tx = map_transaction(&Chain::SmartChain, &transaction, &receipt);
        let metadata = swap_tx.swap_metadata().unwrap();

        assert_eq!(swap_tx.transaction_type, TransactionType::Swap);
        assert_eq!(swap_tx.state, TransactionState::Confirmed);
        assert_eq!(swap_tx.from, "0xBA4D1d35bCe0e8F28E5a3403e7a0b996c5d50AC4");
        assert_eq!(swap_tx.to, "0xBA4D1d35bCe0e8F28E5a3403e7a0b996c5d50AC4");
        assert_eq!(swap_tx.contract.unwrap(), "0x1A0A18AC4BECDDbd6389559687d1A73d8927E416");
        assert_eq!(swap_tx.fee_asset_id, AssetId::from_chain(Chain::SmartChain));
        assert_eq!(metadata.provider, Some(SwapProvider::PancakeswapV3.as_ref().to_string()));
        assert_eq!(metadata.from.asset_id, AssetId::from_token(Chain::SmartChain, "0x55d398326f99059fF775485246999027B3197955"));
        assert_eq!(metadata.from.value, BigUint::parse_bytes(b"2000000000000000000", 10).unwrap());
        assert_eq!(metadata.to.asset_id, AssetId::from_token(Chain::SmartChain, "0x0E09FaBB73Bd3Ade0a17ECC321fD13a19e81cE82"));
        assert_eq!(metadata.to.value, BigUint::parse_bytes(b"1273682274195871312", 10).unwrap());
    }

    #[test]
    fn test_map_pancakeswap_native_to_token_swap() {
        let transaction = load_json_rpc_result::<Transaction>(include_str!("../../../testdata/pancakeswap_bsc_bnb_cake_tx.json"));
        let receipt = load_json_rpc_result::<TransactionReceipt>(include_str!("../../../testdata/pancakeswap_bsc_bnb_cake_tx_receipt.json"));

        let swap_tx = map_transaction(&Chain::SmartChain, &transaction, &receipt);
        let metadata = swap_tx.swap_metadata().unwrap();

        assert_eq!(swap_tx.transaction_type, TransactionType::Swap);
        assert_eq!(swap_tx.state, TransactionState::Confirmed);
        assert_eq!(metadata.provider, Some(SwapProvider::PancakeswapV3.as_ref().to_string()));
        assert_eq!(metadata.from.asset_id, AssetId::from_chain(Chain::SmartChain));
        assert_eq!(metadata.from.value, BigUint::from(500000000000000000u64));
        assert_eq!(metadata.to.asset_id, AssetId::from_token(Chain::SmartChain, "0x0E09FaBB73Bd3Ade0a17ECC321fD13a19e81cE82"));
        assert_eq!(metadata.to.value, BigUint::from(318420568548967828u64));
    }
}
