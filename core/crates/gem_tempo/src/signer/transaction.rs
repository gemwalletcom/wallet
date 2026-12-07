use std::str::FromStr;

use alloy_primitives::{Address, B256, Bytes, U256, keccak256};
use gem_evm::signer::rlp;
use gem_evm::transaction_params::{TransactionCalls, TransactionParams};
use num_bigint::BigInt;
use primitives::{Chain, SignerError, TransactionFee, TransactionLoadInput};
use signer::Signer;

const TEMPO_TX_TYPE_ID: u8 = 0x76;

pub(super) struct TransactionCall {
    to: Address,
    input: Bytes,
}

impl TryFrom<&TransactionParams> for TransactionCall {
    type Error = SignerError;

    fn try_from(params: &TransactionParams) -> Result<Self, Self::Error> {
        if params.value != BigInt::ZERO {
            return Err(SignerError::invalid_input("Tempo's CALLVALUE is always 0; value must route through a TIP-20 call, not msg.value"));
        }
        Ok(Self {
            to: Address::from_str(&params.to).map_err(SignerError::from_display)?,
            input: Bytes::from(params.data.clone()),
        })
    }
}

impl TransactionCall {
    fn encode(&self, out: &mut Vec<u8>) {
        let mut payload = Vec::new();
        rlp::encode_bytes(&mut payload, self.to.as_slice());
        rlp::encode_uint(&mut payload, &U256::ZERO.to_be_bytes::<32>());
        rlp::encode_bytes(&mut payload, &self.input);
        rlp::encode_list(out, &payload);
    }
}

pub(super) struct TempoTransaction {
    chain_id: u64,
    max_priority_fee_per_gas: u128,
    max_fee_per_gas: u128,
    gas_limit: u64,
    nonce: u64,
    fee_token: Address,
    calls: Vec<TransactionCall>,
}

impl TempoTransaction {
    pub(super) fn from_calls(input: &TransactionLoadInput, fee: &TransactionFee, calls: &TransactionCalls) -> Result<Self, SignerError> {
        let (calls, gas_limit) = match calls {
            TransactionCalls::Call(call) => (vec![call], fee.gas_limit()?),
            TransactionCalls::ApproveAndCall { approval, call, call_gas_limit } => (vec![approval, call], fee.gas_limit()? + call_gas_limit),
        };
        Ok(Self {
            chain_id: input.metadata.get_chain_id_u64()?,
            max_priority_fee_per_gas: fee.priority_fee_u64()?.into(),
            max_fee_per_gas: fee.gas_price_u64()?.into(),
            gas_limit,
            nonce: input.metadata.get_sequence()?,
            fee_token: Self::fee_token(input, fee)?,
            calls: calls.into_iter().map(TransactionCall::try_from).collect::<Result<_, _>>()?,
        })
    }

    fn fee_token(input: &TransactionLoadInput, fee: &TransactionFee) -> Result<Address, SignerError> {
        if fee.fee_asset.chain != Chain::Tempo || input.input_type.get_asset().chain() != Chain::Tempo {
            return Err(SignerError::invalid_input("mismatched Tempo fee asset"));
        }
        Address::from_str(fee.fee_asset.get_token_id()?).map_err(SignerError::from_display)
    }

    fn fields(&self) -> Vec<u8> {
        let mut out = Vec::new();
        rlp::encode_uint(&mut out, &self.chain_id.to_be_bytes());
        rlp::encode_uint(&mut out, &self.max_priority_fee_per_gas.to_be_bytes());
        rlp::encode_uint(&mut out, &self.max_fee_per_gas.to_be_bytes());
        rlp::encode_uint(&mut out, &self.gas_limit.to_be_bytes());
        let mut calls = Vec::new();
        for call in &self.calls {
            call.encode(&mut calls);
        }
        rlp::encode_list(&mut out, &calls);
        rlp::encode_list(&mut out, &[]);
        rlp::encode_uint(&mut out, &U256::ZERO.to_be_bytes::<32>());
        rlp::encode_uint(&mut out, &self.nonce.to_be_bytes());
        rlp::encode_bytes(&mut out, &[]);
        rlp::encode_bytes(&mut out, &[]);
        rlp::encode_bytes(&mut out, self.fee_token.as_slice());
        rlp::encode_bytes(&mut out, &[]);
        rlp::encode_list(&mut out, &[]);
        out
    }

    fn envelope(payload: &[u8]) -> Vec<u8> {
        let mut out = vec![TEMPO_TX_TYPE_ID];
        rlp::encode_list(&mut out, payload);
        out
    }

    fn signature_hash(&self) -> B256 {
        keccak256(Self::envelope(&self.fields()))
    }

    pub(super) fn sign(&self, private_key: &[u8]) -> Result<Vec<u8>, SignerError> {
        let signature = Signer::sign_ethereum_digest(self.signature_hash().as_slice(), private_key)?;
        let mut payload = self.fields();
        rlp::encode_bytes(&mut payload, &signature);
        Ok(Self::envelope(&payload))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::mock_tempo_swap_input;
    use primitives::hex;
    use primitives::{
        Asset, AssetId, AssetType,
        asset_constants::{TEMPO_BRIDGED_USDC_TOKEN_ID, TEMPO_PATHUSD_TOKEN_ID, TEMPO_USDT0_TOKEN_ID},
        known_assets::{TEMPO_BRIDGED_USDC, TEMPO_PATHUSD},
        testkit::signer_mock::{TEST_PRIVATE_KEY, TEST_PRIVATE_KEY_ETHEREUM_ADDRESS},
    };

    #[test]
    fn test_sign_is_byte_stable_and_recovers_signer() {
        let transaction = TempoTransaction {
            chain_id: Chain::Tempo.network_id().parse().unwrap(),
            max_priority_fee_per_gas: 0,
            max_fee_per_gas: 20_000_000_000,
            gas_limit: 300_000,
            nonce: 0,
            fee_token: TEMPO_BRIDGED_USDC_TOKEN_ID.parse().unwrap(),
            calls: vec![TransactionCall::try_from(&TransactionParams::new(crate::testkit::TEMPO_TEST_ROUTER_ADDRESS, vec![0xab, 0xcd], BigInt::ZERO)).unwrap()],
        };
        let signed = transaction.sign(&TEST_PRIVATE_KEY).unwrap();

        assert_eq!(
            hex::encode(&signed),
            "76f888821079808504a817c800830493e0dad994a2dc7d0266f0cc50b3eeaf36c9bfcecff1beea918082abcdc0808080809420c000000000000000000000b9537d11c60e8b5080c0b841c3d38922c55d24a60fbea9e1012c22724bf123e3eb8945897966d2f42fe1a94b460d7e811e19b3d033c08ea6fda4067355b5115ba79f9dd15ad0f381e5edd0771b"
        );

        let hash = transaction.signature_hash();
        assert_eq!(hex::encode(hash), "0ab41dc111006b724a6c72b55621146c6a264064c718db369fe1ac6657d5db57");

        let signature_bytes = &signed[signed.len() - 65..];
        assert_eq!(Signer::recover_ethereum_address(&hash.0, signature_bytes).unwrap(), TEST_PRIVATE_KEY_ETHEREUM_ADDRESS);
    }

    #[test]
    fn test_fee_token() {
        let usdc = TEMPO_BRIDGED_USDC.clone();
        let user_token = TEMPO_USDT0_TOKEN_ID;

        let token_input = mock_tempo_swap_input(usdc.clone(), usdc.id.clone(), None);
        assert_eq!(TempoTransaction::fee_token(&token_input, &token_input.fee).unwrap(), TEMPO_BRIDGED_USDC_TOKEN_ID.parse::<Address>().unwrap());

        let user_token_input = mock_tempo_swap_input(
            usdc.clone(),
            Asset::mock_with_params(Chain::Tempo, Some(user_token.to_string()), "User USD".to_string(), "USD".to_string(), 6, AssetType::TIP20).id,
            None,
        );
        assert_eq!(TempoTransaction::fee_token(&user_token_input, &user_token_input.fee).unwrap(), user_token.parse::<Address>().unwrap());

        let pathusd_input = mock_tempo_swap_input(usdc.clone(), TEMPO_PATHUSD.id.clone(), None);
        assert_eq!(TempoTransaction::fee_token(&pathusd_input, &pathusd_input.fee).unwrap(), TEMPO_PATHUSD_TOKEN_ID.parse::<Address>().unwrap());

        let native_input = mock_tempo_swap_input(usdc.clone(), AssetId::from_chain(Chain::Tempo), None);
        assert_eq!(TempoTransaction::fee_token(&native_input, &native_input.fee).unwrap_err(), SignerError::invalid_input("Token ID required"));

        let wrong_chain_input = mock_tempo_swap_input(usdc.clone(), AssetId::from_chain(Chain::Ethereum), None);
        assert_eq!(TempoTransaction::fee_token(&wrong_chain_input, &wrong_chain_input.fee).unwrap_err(), SignerError::invalid_input("mismatched Tempo fee asset"));

        let ethereum_input = mock_tempo_swap_input(Asset::mock_eth(), AssetId::from_chain(Chain::Ethereum), None);
        assert_eq!(TempoTransaction::fee_token(&ethereum_input, &ethereum_input.fee).unwrap_err(), SignerError::invalid_input("mismatched Tempo fee asset"));
    }
}
