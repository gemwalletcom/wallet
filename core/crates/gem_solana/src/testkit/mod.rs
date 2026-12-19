mod account_data_mock;
mod block_transaction_mock;
mod clock_mock;
mod epoch_info_mock;
mod instruction_mock;
mod lookup_table_mock;
mod message_mock;
mod pubkey_mock;
#[cfg(feature = "rpc")]
mod simulation_mock;
mod siws_mock;
mod token_account_info_mock;
mod token_balance_mock;
mod transaction_mock;

pub(crate) use pubkey_mock::test_wallet_pubkey;
#[cfg(feature = "rpc")]
pub(crate) use simulation_mock::MockSimulationNode;
pub(crate) use siws_mock::mock_siws_message;
pub(crate) use transaction_mock::{TEST_LEGACY_TX, TEST_MAYAN_V0_TX, mock_transaction, mock_transaction_with_accounts, mock_v0_transaction, mock_v1_mainnet_transaction_bytes, mock_v1_transaction};
#[cfg(feature = "signer")]
pub(crate) use transaction_mock::{mock_durable_nonce_transaction, mock_legacy_transaction};

pub(crate) const TEST_BLOCKHASH: [u8; 32] = [1; 32];
pub(crate) const TEST_CLOCK_DATA: &str = "+ZJIGwAAAAB7mtFqAAAAACMEAAAAAAAAJAQAAAAAAAD0b9JqAAAAAA==";
