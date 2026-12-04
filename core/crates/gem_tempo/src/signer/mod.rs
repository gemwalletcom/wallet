mod transaction;

use primitives::hex;

use gem_evm::signer::EvmChainSigner;
use gem_evm::transaction_params::transaction_calls;
use primitives::{ChainSigner, SignerError, SignerInput, swap::SwapQuoteDataType};

use transaction::TempoTransaction;

pub struct TempoSigner;

impl ChainSigner for TempoSigner {
    fn sign_transfer(&self, _input: &SignerInput, _private_key: &[u8]) -> Result<String, SignerError> {
        Err(SignerError::invalid_input("Tempo does not support native transfers"))
    }

    fn sign_token_transfer(&self, input: &SignerInput, private_key: &[u8]) -> Result<String, SignerError> {
        sign_transaction(input, private_key)
    }

    fn sign_token_approval(&self, input: &SignerInput, private_key: &[u8]) -> Result<String, SignerError> {
        sign_transaction(input, private_key)
    }

    fn sign_swap(&self, input: &SignerInput, private_key: &[u8]) -> Result<Vec<String>, SignerError> {
        match input.input_type.get_swap_data()?.data.data_type {
            SwapQuoteDataType::Transfer => SignerError::invalid_input_err("unsupported Tempo transfer swap"),
            SwapQuoteDataType::Contract => Ok(vec![sign_transaction(input, private_key)?]),
        }
    }

    fn sign_data(&self, input: &SignerInput, private_key: &[u8]) -> Result<String, SignerError> {
        sign_transaction(input, private_key)
    }

    fn sign_message(&self, message: &[u8], private_key: &[u8]) -> Result<String, SignerError> {
        EvmChainSigner.sign_message(message, private_key)
    }
}

fn sign_transaction(input: &SignerInput, private_key: &[u8]) -> Result<String, SignerError> {
    let transaction = TempoTransaction::from_calls(input, &input.fee, &transaction_calls(input)?)?;
    Ok(hex::encode(transaction.sign(private_key)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{TEMPO_TEST_ROUTER_ADDRESS, mock_tempo_generic_input, mock_tempo_signer_input, mock_tempo_swap_input};
    use gem_evm::constants::TOKEN_TRANSFER_GAS_LIMIT;
    use primitives::testkit::signer_mock::TEST_PRIVATE_KEY;
    use primitives::{
        Asset, Chain, TransactionInputType, TransferDataExtra,
        asset_constants::{TEMPO_BRIDGED_USDC_TOKEN_ID, TEMPO_USDT0_ASSET_ID},
        known_assets::{TEMPO_BRIDGED_USDC, TEMPO_PATHUSD},
        swap::{ApprovalData, SwapData, SwapQuoteData},
    };

    #[test]
    fn test_rejects_native_transfer() {
        let input = mock_tempo_signer_input(
            TransactionInputType::Transfer { asset: Asset::mock_with_chain(Chain::Tempo) },
            "1000000",
            TOKEN_TRANSFER_GAS_LIMIT,
            TEMPO_USDT0_ASSET_ID.clone(),
        );
        assert_eq!(TempoSigner.sign_transfer(&input, &TEST_PRIVATE_KEY).unwrap_err(), SignerError::invalid_input("Tempo does not support native transfers"));
    }

    #[test]
    fn test_sign_token_transfer() {
        let input = mock_tempo_signer_input(TransactionInputType::Transfer { asset: TEMPO_PATHUSD.clone() }, "10000", TOKEN_TRANSFER_GAS_LIMIT, TEMPO_USDT0_ASSET_ID.clone());
        assert_eq!(
            TempoSigner.sign_token_transfer(&input, &TEST_PRIVATE_KEY).unwrap(),
            "76f8d0821079843b9aca008504a817c80082fde8f85ef85c9420c000000000000000000000000000000000000080b844a9059cbb0000000000000000000000002b5ad5c4795c026514f8317c7a215e218dccd6cf0000000000000000000000000000000000000000000000000000000000002710c0808080809420c00000000000000000000014f22ca97301eb7380c0b841d37f1f194cb38a8c1411bfc89677ec4f1f48a06ed9c5bf8ef6e12c0ef73f00ed15fafcb85062d137d9b55038c67c8d60aa7275cd2e1a9a64f781b60699b03db01c"
        );
    }

    #[test]
    fn test_sign_token_approval() {
        let input = mock_tempo_signer_input(
            TransactionInputType::TokenApprove {
                asset: TEMPO_BRIDGED_USDC.clone(),
                approval_data: ApprovalData {
                    token: TEMPO_BRIDGED_USDC_TOKEN_ID.to_string(),
                    ..ApprovalData::mock()
                },
            },
            "0",
            TOKEN_TRANSFER_GAS_LIMIT,
            TEMPO_USDT0_ASSET_ID.clone(),
        );
        assert_eq!(
            TempoSigner.sign_token_approval(&input, &TEST_PRIVATE_KEY).unwrap(),
            "76f8d0821079843b9aca008504a817c80082fde8f85ef85c9420c000000000000000000000b9537d11c60e8b5080b844095ea7b30000000000000000000000002b5ad5c4795c026514f8317c7a215e218dccd6cfffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffc0808080809420c00000000000000000000014f22ca97301eb7380c0b84102e105ec17881fe4abcc23490547385a8b1f78678580146e8862db107f2b662932a732fb041d8a280fd7643731b8e45feec87cc7dcfc17768d95dd1ba497a33f1c"
        );
    }

    #[test]
    fn test_sign_data() {
        let extra = TransferDataExtra {
            to: TEMPO_TEST_ROUTER_ADDRESS.to_string(),
            data: Some(vec![0xab, 0xcd]),
            gas_limit: Some(300_000.into()),
            ..TransferDataExtra::mock()
        };
        let input = mock_tempo_signer_input(TransactionInputType::mock_generic(TEMPO_PATHUSD.clone(), extra), "0", 100_000, TEMPO_USDT0_ASSET_ID.clone());
        assert_eq!(
            TempoSigner.sign_data(&input, &TEST_PRIVATE_KEY).unwrap(),
            "76f88c821079843b9aca008504a817c800830186a0dad994a2dc7d0266f0cc50b3eeaf36c9bfcecff1beea918082abcdc0808080809420c00000000000000000000014f22ca97301eb7380c0b841c04a35dd140d1713a54fcdc2ed189b611f4be76c2e1efa68614b3190375e989b030cbbacd46652c0f4f52166ec832cb3e8639eaf6c7d9a77a349ca837df10c5f1c",
            "the fee's gas limit is signed, the one shown and balance-checked"
        );

        let payment = TransactionInputType::mock_payment(
            TEMPO_PATHUSD.clone(),
            TransferDataExtra {
                to: TEMPO_TEST_ROUTER_ADDRESS.to_string(),
                data: Some(vec![0xab, 0xcd]),
                ..TransferDataExtra::mock()
            },
        );
        let payment_input = mock_tempo_signer_input(payment, "0", 100_000, TEMPO_USDT0_ASSET_ID.clone());
        assert_eq!(
            TempoSigner.sign_data(&payment_input, &TEST_PRIVATE_KEY).unwrap(),
            "76f88c821079843b9aca008504a817c800830186a0dad994a2dc7d0266f0cc50b3eeaf36c9bfcecff1beea918082abcdc0808080809420c00000000000000000000014f22ca97301eb7380c0b841c04a35dd140d1713a54fcdc2ed189b611f4be76c2e1efa68614b3190375e989b030cbbacd46652c0f4f52166ec832cb3e8639eaf6c7d9a77a349ca837df10c5f1c"
        );

        let value_input = mock_tempo_signer_input(mock_tempo_generic_input(TEMPO_TEST_ROUTER_ADDRESS, vec![0xab, 0xcd]), "1", 100_000, TEMPO_USDT0_ASSET_ID.clone());
        assert_eq!(
            TempoSigner.sign_data(&value_input, &TEST_PRIVATE_KEY).unwrap_err(),
            SignerError::invalid_input("Tempo's CALLVALUE is always 0; value must route through a TIP-20 call, not msg.value")
        );
    }

    #[test]
    fn test_sign_swap() {
        let signer = TempoSigner;
        let usdc = TEMPO_BRIDGED_USDC.clone();

        let input = mock_tempo_swap_input(usdc.clone(), usdc.id.clone(), None);
        assert_eq!(
            signer.sign_swap(&input, &TEST_PRIVATE_KEY).unwrap(),
            vec![
                "76f88c821079843b9aca008504a817c8008307a120dad994a2dc7d0266f0cc50b3eeaf36c9bfcecff1beea918082abcdc0808080809420c000000000000000000000b9537d11c60e8b5080c0b841ed4158d43d9de7697b3d19905fea7b291143cbcc0378cf9e1be6d27db8e97dae7fe047d546325b111fd00a89f6efe3ae62cb86e362820cb81968e18d0c79862c1b"
            ]
        );

        let approval = ApprovalData {
            token: TEMPO_BRIDGED_USDC_TOKEN_ID.to_string(),
            ..ApprovalData::mock()
        };
        let input_with_approval = mock_tempo_swap_input(usdc.clone(), usdc.id.clone(), Some(approval.clone()));
        assert_eq!(
            signer.sign_swap(&input_with_approval, &TEST_PRIVATE_KEY).unwrap(),
            vec![
                "76f8eb821079843b9aca008504a817c80083089f08f878f85c9420c000000000000000000000b9537d11c60e8b5080b844095ea7b30000000000000000000000002b5ad5c4795c026514f8317c7a215e218dccd6cfffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffd994a2dc7d0266f0cc50b3eeaf36c9bfcecff1beea918082abcdc0808080809420c000000000000000000000b9537d11c60e8b5080c0b841eacc212286d3c5c1cb0b71e0ce4b5e7cfef1beddb675a00939c9910854089dc613549c3fd57e4774df9de7714d755c4e9ba1e7c0935adb85a64a1c4a44fd83d41c"
            ]
        );

        let missing_gas_limit_input = mock_tempo_signer_input(
            TransactionInputType::mock_swap(
                usdc.clone(),
                SwapQuoteData {
                    approval: Some(approval),
                    ..SwapQuoteData::mock_contract_call(TEMPO_TEST_ROUTER_ADDRESS, "0", "abcd", None)
                },
            ),
            "0",
            TOKEN_TRANSFER_GAS_LIMIT,
            usdc.id.clone(),
        );
        assert_eq!(
            signer.sign_swap(&missing_gas_limit_input, &TEST_PRIVATE_KEY).unwrap_err(),
            SignerError::invalid_input("missing gas limit for the call after approval")
        );

        let value_input = mock_tempo_signer_input(
            TransactionInputType::mock_swap(usdc.clone(), SwapQuoteData::mock_contract_call(TEMPO_TEST_ROUTER_ADDRESS, "1", "abcd", None)),
            "0",
            TOKEN_TRANSFER_GAS_LIMIT,
            usdc.id.clone(),
        );
        assert_eq!(
            signer.sign_swap(&value_input, &TEST_PRIVATE_KEY).unwrap_err(),
            SignerError::invalid_input("Tempo's CALLVALUE is always 0; value must route through a TIP-20 call, not msg.value")
        );

        let pathusd_input = mock_tempo_swap_input(TEMPO_PATHUSD.clone(), TEMPO_PATHUSD.id.clone(), None);
        assert_eq!(
            signer.sign_swap(&pathusd_input, &TEST_PRIVATE_KEY).unwrap(),
            vec![
                "76f88c821079843b9aca008504a817c8008307a120dad994a2dc7d0266f0cc50b3eeaf36c9bfcecff1beea918082abcdc0808080809420c000000000000000000000000000000000000080c0b841bb18fb84e469f215edd9283dcb13d1d564bef790dd861b9abc89a145c76af3d04b3d9f6a5b509cc72010ee3258f058ac2e68b1dc6fea615e2a57cadbac9d3b3a1b"
            ]
        );

        let transfer_input = mock_tempo_signer_input(
            TransactionInputType::Swap {
                from_asset: TEMPO_PATHUSD.clone(),
                to_asset: TEMPO_BRIDGED_USDC.clone(),
                swap_data: SwapData {
                    data: SwapQuoteData {
                        to: TEMPO_TEST_ROUTER_ADDRESS.to_string(),
                        data_type: SwapQuoteDataType::Transfer,
                        ..SwapQuoteData::mock()
                    },
                    ..SwapData::mock()
                },
            },
            "10000",
            TOKEN_TRANSFER_GAS_LIMIT,
            TEMPO_USDT0_ASSET_ID.clone(),
        );
        assert_eq!(signer.sign_swap(&transfer_input, &TEST_PRIVATE_KEY).unwrap_err(), SignerError::invalid_input("unsupported Tempo transfer swap"));
    }
}
