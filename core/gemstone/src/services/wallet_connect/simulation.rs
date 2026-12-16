use gem_evm::transaction::decode_calldata;
use gem_solana::{Pubkey, VersionedTransactionExt, decode_transaction};
use gem_sui::tx_builder::changes_address_signers;
use gem_tron::decode_wallet_connect_contract;
use gem_wallet_connect::WCEthereumTransaction;
use gem_wallet_connect::{EvmTransactionKind, SignDigestType, SignMessageValidation, WalletConnectRequestHandler, WalletConnectTransaction, WalletConnectTransactionType, validate_send_transaction, validate_sign_message};
use primitives::{Chain, SimulationSeverity, SimulationWarning, SimulationWarningType, ValueAccess};

pub(crate) fn parse_eip712_message(data: &str) -> Option<gem_evm::eip712::EIP712Message> {
    serde_json::from_str(data).ok().and_then(|value| gem_evm::eip712::parse_eip712_json(&value).ok())
}

pub(crate) fn sign_message_validation_warnings(chain: Chain, sign_type: &SignDigestType, data: &str, session_domain: &str) -> Vec<SimulationWarning> {
    let input = SignMessageValidation { chain, sign_type, data, session_domain };

    validate_sign_message(&input).err().into_iter().map(SimulationWarning::validation_error).collect()
}

pub(crate) fn send_transaction_validation_warnings(transaction_type: &WalletConnectTransactionType, data: &str, signer_address: &str) -> Vec<SimulationWarning> {
    let warning = match transaction_type {
        WalletConnectTransactionType::Ethereum => None,
        WalletConnectTransactionType::Solana { .. } => solana_account_control_warning(data, signer_address),
        WalletConnectTransactionType::Sui { .. } => sui_account_control_warning(data),
        WalletConnectTransactionType::Ton { .. } => validate_send_transaction(transaction_type, data).err().map(SimulationWarning::validation_error),
        WalletConnectTransactionType::Tron { .. } => tron_token_warning(data),
    };
    warning.into_iter().collect()
}

fn solana_account_control_warning(data: &str, signer_address: &str) -> Option<SimulationWarning> {
    let wallet = Pubkey::from_base58(signer_address).ok()?;
    let transaction = decode_transaction(&encoded_transaction(data)?).ok()?;
    transaction.assigns_account(&wallet).then(SimulationWarning::account_control_change)
}

fn sui_account_control_warning(data: &str) -> Option<SimulationWarning> {
    changes_address_signers(&encoded_transaction(data)?).ok()?.then(SimulationWarning::account_control_change)
}

fn encoded_transaction(data: &str) -> Option<String> {
    let request: serde_json::Value = serde_json::from_str(data).ok()?;
    request.get_string("transaction").ok().map(String::from)
}

fn tron_token_warning(data: &str) -> Option<SimulationWarning> {
    let token = decode_wallet_connect_contract(data).ok()??.token?;
    let message = format!("This call also sends {} base units of TRC-10 token {}", token.value, token.id);
    Some(SimulationWarning::new(SimulationSeverity::Warning, SimulationWarningType::ValidationError, Some(message)))
}

pub(crate) fn decode_ethereum_transaction(chain: Chain, data: &str) -> Result<(WCEthereumTransaction, EvmTransactionKind), String> {
    let transaction = WalletConnectRequestHandler::decode_send_transaction(chain, WalletConnectTransactionType::Ethereum, data.to_string())?;
    match transaction {
        WalletConnectTransaction::Ethereum { data, kind } => Ok((data, kind)),
        _ => Err("Invalid Ethereum transaction".to_string()),
    }
}

pub(crate) fn decode_ethereum_calldata(transaction: &WCEthereumTransaction) -> Result<Vec<u8>, String> {
    Ok(transaction.data.as_deref().map(decode_calldata).transpose()?.unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_encoding::{encode_base58, encode_base64};
    use gem_solana::{AccountMeta, Instruction, TransactionBuilder, instructions::program_ids::system_program};
    use primitives::TransferDataOutputType;

    fn tron_call(call_token_value: u64) -> String {
        serde_json::json!({
            "transaction": {
                "raw_data": {
                    "contract": [{
                        "type": "TriggerSmartContract",
                        "parameter": {
                            "value": {
                                "owner_address": "415cd0fb0ab3ce40f3051414c604b27756e69e43db",
                                "contract_address": "41a614f803b6fd780986a42c78ec9c7f77e6ded13c",
                                "data": "deadbeef",
                                "call_token_value": call_token_value,
                                "token_id": 1_002_000,
                            }
                        }
                    }],
                    "expiration": 1_539_331_479_000u64,
                    "ref_block_bytes": "7b3b",
                    "ref_block_hash": "b21ace8d6ac20e7e",
                    "timestamp": 1_539_295_479_000u64,
                }
            }
        })
        .to_string()
    }

    #[test]
    fn test_a_tron_call_spending_a_trc10_token_warns_without_stopping_confirm() {
        let transaction_type = WalletConnectTransactionType::Tron {
            output_type: TransferDataOutputType::EncodedTransaction,
        };

        assert_eq!(send_transaction_validation_warnings(&transaction_type, &tron_call(0), ""), vec![]);

        let warnings = send_transaction_validation_warnings(&transaction_type, &tron_call(1_500), "");
        assert_eq!(
            warnings,
            vec![SimulationWarning::new(
                SimulationSeverity::Warning,
                SimulationWarningType::ValidationError,
                Some("This call also sends 1500 base units of TRC-10 token 1002000".to_string())
            )]
        );
    }

    #[test]
    fn test_a_sui_transaction_changing_the_account_signers_is_a_critical_warning() {
        for output_type in [TransferDataOutputType::EncodedTransaction, TransferDataOutputType::Signature] {
            let transaction_type = WalletConnectTransactionType::Sui { output_type };
            let request = |module: &str| {
                let transaction = serde_json::json!({ "version": 2, "inputs": [], "commands": [{ "MoveCall": { "package": "0x2", "module": module, "function": "enable" } }] });
                serde_json::json!({ "transaction": transaction.to_string() }).to_string()
            };

            assert_eq!(send_transaction_validation_warnings(&transaction_type, &request("address_alias"), ""), vec![SimulationWarning::account_control_change()]);
            assert_eq!(send_transaction_validation_warnings(&transaction_type, &request("clock"), ""), vec![]);
        }
    }

    #[test]
    fn test_a_solana_transaction_assigning_the_wallet_to_a_program_is_a_critical_warning() {
        let wallet = Pubkey::new([1; 32]);
        let new_account = Pubkey::new([2; 32]);
        let request = |account: Pubkey| {
            let mut builder = TransactionBuilder::new(wallet, [7; 32]);
            builder.add_instruction(Instruction {
                program_id: system_program(),
                accounts: vec![AccountMeta::new_signer_writable(account)],
                data: [vec![1, 0, 0, 0], vec![9; 32]].concat(),
            });
            serde_json::json!({ "transaction": encode_base64(&builder.build().unwrap().serialize().unwrap()) }).to_string()
        };

        for output_type in [TransferDataOutputType::EncodedTransaction, TransferDataOutputType::Signature] {
            let transaction_type = WalletConnectTransactionType::Solana { output_type };

            assert_eq!(
                send_transaction_validation_warnings(&transaction_type, &request(wallet), &wallet.to_base58()),
                vec![SimulationWarning::account_control_change()]
            );
            assert_eq!(
                send_transaction_validation_warnings(&transaction_type, &request(new_account), &wallet.to_base58()),
                vec![],
                "a dapp may assign an account it creates"
            );
        }
    }

    #[test]
    fn test_siws_origin_mismatch_is_a_critical_warning() {
        let data = encode_base58(include_str!("../../../../crates/gem_solana/testdata/siws_sign_in.txt"));
        assert_eq!(sign_message_validation_warnings(Chain::Solana, &SignDigestType::Base58, &data, "https://example.com"), vec![]);
        assert_eq!(
            sign_message_validation_warnings(Chain::Solana, &SignDigestType::Base58, &data, "https://other.xyz"),
            vec![SimulationWarning::validation_error("SIWS domain does not match session origin")]
        );
    }

    #[test]
    fn decode_ethereum_transaction_with_calldata_decodes_bytes() {
        let data = serde_json::json!({
            "from": "0xF977814e90dA44bFA03b6295A0616a897441aceC",
            "to": "0x1111111111111111111111111111111111111111",
            "data": "0xa9059cbb",
        })
        .to_string();

        let (transaction, _) = decode_ethereum_transaction(Chain::Ethereum, &data).unwrap();

        assert_eq!(decode_ethereum_calldata(&transaction).unwrap(), vec![0xa9, 0x05, 0x9c, 0xbb]);
    }

    #[test]
    fn decode_ethereum_transaction_without_calldata_decodes_empty_bytes() {
        let data = serde_json::json!({
            "from": "0xF977814e90dA44bFA03b6295A0616a897441aceC",
            "to": "0x1111111111111111111111111111111111111111",
            "value": "0x0",
        })
        .to_string();

        let (transaction, _) = decode_ethereum_transaction(Chain::Ethereum, &data).unwrap();

        assert!(decode_ethereum_calldata(&transaction).unwrap().is_empty());
    }
}
