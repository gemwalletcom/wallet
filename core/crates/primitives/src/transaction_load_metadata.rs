use std::fmt::{self, Debug, Formatter};
use std::sync::Arc;

use num_bigint::BigUint;

use crate::{UTXO, contract_call_data::ContractCallData, solana_nft::SolanaNftStandard, solana_token_program::SolanaTokenProgramId, stake_type::TronStakeData};

pub struct AgentPrivateKey(String);

impl AgentPrivateKey {
    pub fn new(value: String) -> Self {
        Self(value)
    }

    pub fn key(&self) -> &str {
        &self.0
    }
}

impl Debug for AgentPrivateKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("AgentPrivateKey([REDACTED])")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnifiedAccountSwitch {
    Agent,
    User,
}

#[derive(Debug, Clone)]
pub struct HyperliquidOrder {
    pub approve_agent_required: bool,
    pub approve_referral_required: bool,
    pub approve_builder_required: bool,
    pub unified_account_switch: Option<UnifiedAccountSwitch>,
    pub builder_fee_bps: u32,
    pub agent_name: String,
    pub agent_address: String,
    pub agent_private_key: Arc<AgentPrivateKey>,
}

#[derive(Debug, Clone)]
pub enum TransactionLoadMetadata {
    None,
    Solana {
        sender_token_address: Option<String>,
        recipient_token_address: Option<String>,
        token_program: Option<SolanaTokenProgramId>,
        nft: Option<SolanaNftStandard>,
        block_hash: String,
        references: Vec<String>,
        is_destination_address_exist: Option<bool>,
    },
    Ton {
        sender_token_address: Option<String>,
        recipient_token_address: Option<String>,
        sequence: u64,
    },
    Cosmos {
        account_number: u64,
        sequence: u64,
        chain_id: String,
    },
    Bitcoin {
        utxos: Vec<UTXO>,
    },
    Zcash {
        utxos: Vec<UTXO>,
        branch_id: String,
    },
    Cardano {
        utxos: Vec<UTXO>,
        block_number: u64,
    },
    Evm {
        nonce: u64,
        chain_id: u64,
        contract_call: Option<ContractCallData>,
    },
    Near {
        sequence: u64,
        block_hash: String,
        is_destination_address_exist: Option<bool>,
    },
    Stellar {
        sequence: u64,
        is_destination_address_exist: bool,
    },
    Xrp {
        sequence: u64,
        block_number: u64,
        is_destination_address_exist: bool,
        is_destination_tag_required: bool,
    },
    Algorand {
        sequence: u64,
        block_hash: String,
        chain_id: String,
    },
    Aptos {
        sequence: u64,
        data: Option<String>,
    },
    Polkadot {
        sequence: u64,
        genesis_hash: String,
        block_hash: String,
        block_number: u64,
        spec_version: u64,
        transaction_version: u64,
        period: u64,
    },
    Tron {
        block_number: u64,
        block_version: u64,
        block_timestamp: u64,
        transaction_tree_root: String,
        parent_hash: String,
        witness_address: String,
        stake_data: TronStakeData,
    },
    Sui {
        message_bytes: String,
    },
    Hyperliquid {
        order: Option<HyperliquidOrder>,
    },
}

impl TransactionLoadMetadata {
    pub fn get_sequence(&self) -> Result<u64, Box<dyn std::error::Error + Send + Sync>> {
        match self {
            TransactionLoadMetadata::Ton { sequence, .. } => Ok(*sequence),
            TransactionLoadMetadata::Cosmos { sequence, .. } => Ok(*sequence),
            TransactionLoadMetadata::Near { sequence, .. } => Ok(*sequence),
            TransactionLoadMetadata::Stellar { sequence, .. } => Ok(*sequence),
            TransactionLoadMetadata::Xrp { sequence, .. } => Ok(*sequence),
            TransactionLoadMetadata::Algorand { sequence, .. } => Ok(*sequence),
            TransactionLoadMetadata::Aptos { sequence, .. } => Ok(*sequence),
            TransactionLoadMetadata::Polkadot { sequence, .. } => Ok(*sequence),
            TransactionLoadMetadata::Evm { nonce, .. } => Ok(*nonce),
            _ => Err("Sequence not available for this metadata type".into()),
        }
    }

    pub fn with_nonce_after_pending(self, pending_nonces: &[u64]) -> Self {
        match self {
            TransactionLoadMetadata::Evm { nonce, chain_id, contract_call } => TransactionLoadMetadata::Evm {
                nonce: (nonce..).find(|candidate| !pending_nonces.contains(candidate)).unwrap_or(nonce),
                chain_id,
                contract_call,
            },
            metadata => metadata,
        }
    }

    pub fn get_block_number(&self) -> Result<u64, Box<dyn std::error::Error + Send + Sync>> {
        match self {
            TransactionLoadMetadata::Polkadot { block_number, .. } => Ok(*block_number),
            TransactionLoadMetadata::Tron { block_number, .. } => Ok(*block_number),
            TransactionLoadMetadata::Xrp { block_number, .. } => Ok(*block_number),
            TransactionLoadMetadata::Cardano { block_number, .. } => Ok(*block_number),
            _ => Err("Block number not available for this metadata type".into()),
        }
    }

    pub fn get_block_hash(&self) -> Result<String, Box<dyn std::error::Error + Send + Sync>> {
        match self {
            TransactionLoadMetadata::Solana { block_hash, .. } => Ok(block_hash.clone()),
            TransactionLoadMetadata::Near { block_hash, .. } => Ok(block_hash.clone()),
            TransactionLoadMetadata::Algorand { block_hash, .. } => Ok(block_hash.clone()),
            TransactionLoadMetadata::Polkadot { block_hash, .. } => Ok(block_hash.clone()),
            _ => Err("Block hash not available for this metadata type".into()),
        }
    }

    pub fn get_zcash_branch_id(&self) -> Option<u32> {
        let TransactionLoadMetadata::Zcash { branch_id, .. } = self else {
            return None;
        };
        let bytes: [u8; 4] = crate::decode_hex(branch_id).ok()?.try_into().ok()?;
        Some(u32::from_be_bytes(bytes))
    }

    pub fn get_account_number(&self) -> Result<u64, Box<dyn std::error::Error + Send + Sync>> {
        match self {
            TransactionLoadMetadata::Cosmos { account_number, .. } => Ok(*account_number),
            _ => Err("Account number not available for this metadata type".into()),
        }
    }

    pub fn get_chain_id(&self) -> Result<String, Box<dyn std::error::Error + Send + Sync>> {
        match self {
            TransactionLoadMetadata::Cosmos { chain_id, .. } => Ok(chain_id.clone()),
            TransactionLoadMetadata::Algorand { chain_id, .. } => Ok(chain_id.clone()),
            TransactionLoadMetadata::Evm { chain_id, .. } => Ok(chain_id.to_string()),
            _ => Err("Chain ID not available for this metadata type".into()),
        }
    }

    pub fn get_utxos(&self) -> Result<Vec<crate::UTXO>, Box<dyn std::error::Error + Send + Sync>> {
        match self {
            TransactionLoadMetadata::Bitcoin { utxos } => Ok(utxos.clone()),
            TransactionLoadMetadata::Zcash { utxos, .. } => Ok(utxos.clone()),
            TransactionLoadMetadata::Cardano { utxos, .. } => Ok(utxos.clone()),
            _ => Err("UTXOs not available for this metadata type".into()),
        }
    }

    pub fn get_utxo_value(&self) -> Option<BigUint> {
        match self {
            TransactionLoadMetadata::Bitcoin { utxos } | TransactionLoadMetadata::Zcash { utxos, .. } | TransactionLoadMetadata::Cardano { utxos, .. } => Some(utxos.iter().map(|utxo| &utxo.value).sum()),
            TransactionLoadMetadata::None
            | TransactionLoadMetadata::Solana { .. }
            | TransactionLoadMetadata::Ton { .. }
            | TransactionLoadMetadata::Cosmos { .. }
            | TransactionLoadMetadata::Evm { .. }
            | TransactionLoadMetadata::Near { .. }
            | TransactionLoadMetadata::Stellar { .. }
            | TransactionLoadMetadata::Xrp { .. }
            | TransactionLoadMetadata::Algorand { .. }
            | TransactionLoadMetadata::Aptos { .. }
            | TransactionLoadMetadata::Polkadot { .. }
            | TransactionLoadMetadata::Tron { .. }
            | TransactionLoadMetadata::Sui { .. }
            | TransactionLoadMetadata::Hyperliquid { .. } => None,
        }
    }

    pub fn is_destination_account_missing(&self) -> bool {
        match self {
            TransactionLoadMetadata::Near { is_destination_address_exist, .. } => *is_destination_address_exist == Some(false),
            TransactionLoadMetadata::None
            | TransactionLoadMetadata::Bitcoin { .. }
            | TransactionLoadMetadata::Zcash { .. }
            | TransactionLoadMetadata::Cardano { .. }
            | TransactionLoadMetadata::Solana { .. }
            | TransactionLoadMetadata::Ton { .. }
            | TransactionLoadMetadata::Cosmos { .. }
            | TransactionLoadMetadata::Evm { .. }
            | TransactionLoadMetadata::Stellar { .. }
            | TransactionLoadMetadata::Xrp { .. }
            | TransactionLoadMetadata::Algorand { .. }
            | TransactionLoadMetadata::Aptos { .. }
            | TransactionLoadMetadata::Polkadot { .. }
            | TransactionLoadMetadata::Tron { .. }
            | TransactionLoadMetadata::Sui { .. }
            | TransactionLoadMetadata::Hyperliquid { .. } => false,
        }
    }

    pub fn is_memo_required(&self) -> bool {
        match self {
            TransactionLoadMetadata::Xrp { is_destination_tag_required, .. } => *is_destination_tag_required,
            TransactionLoadMetadata::None
            | TransactionLoadMetadata::Bitcoin { .. }
            | TransactionLoadMetadata::Zcash { .. }
            | TransactionLoadMetadata::Cardano { .. }
            | TransactionLoadMetadata::Solana { .. }
            | TransactionLoadMetadata::Ton { .. }
            | TransactionLoadMetadata::Cosmos { .. }
            | TransactionLoadMetadata::Evm { .. }
            | TransactionLoadMetadata::Near { .. }
            | TransactionLoadMetadata::Stellar { .. }
            | TransactionLoadMetadata::Algorand { .. }
            | TransactionLoadMetadata::Aptos { .. }
            | TransactionLoadMetadata::Polkadot { .. }
            | TransactionLoadMetadata::Tron { .. }
            | TransactionLoadMetadata::Sui { .. }
            | TransactionLoadMetadata::Hyperliquid { .. } => false,
        }
    }

    pub fn get_is_destination_address_exist(&self) -> Result<bool, Box<dyn std::error::Error + Send + Sync>> {
        match self {
            TransactionLoadMetadata::Solana {
                is_destination_address_exist: Some(is_destination_address_exist),
                ..
            }
            | TransactionLoadMetadata::Near {
                is_destination_address_exist: Some(is_destination_address_exist),
                ..
            } => Ok(*is_destination_address_exist),
            TransactionLoadMetadata::Stellar { is_destination_address_exist, .. } | TransactionLoadMetadata::Xrp { is_destination_address_exist, .. } => Ok(*is_destination_address_exist),
            _ => Err("Destination existence flag not available for this metadata type".into()),
        }
    }

    pub fn get_recipient_token_address(&self) -> Result<Option<String>, Box<dyn std::error::Error + Send + Sync>> {
        match self {
            TransactionLoadMetadata::Solana { recipient_token_address, .. } => Ok(recipient_token_address.clone()),
            TransactionLoadMetadata::Ton { recipient_token_address, .. } => Ok(recipient_token_address.clone()),
            _ => Err("Recipient token address not available for this metadata type".into()),
        }
    }

    pub fn get_sender_token_address(&self) -> Result<Option<String>, Box<dyn std::error::Error + Send + Sync>> {
        match self {
            TransactionLoadMetadata::Solana { sender_token_address, .. } => Ok(sender_token_address.clone()),
            TransactionLoadMetadata::Ton { sender_token_address, .. } => Ok(sender_token_address.clone()),
            _ => Err("Sender token address not available for this metadata type".into()),
        }
    }

    pub fn get_solana_token_program_id(&self) -> Result<Option<SolanaTokenProgramId>, Box<dyn std::error::Error + Send + Sync>> {
        match self {
            TransactionLoadMetadata::Solana { token_program, .. } => Ok(token_program.clone()),
            _ => Err("Solana token program not available for this metadata type".into()),
        }
    }

    pub fn get_solana_references(&self) -> Result<&[String], Box<dyn std::error::Error + Send + Sync>> {
        match self {
            TransactionLoadMetadata::Solana { references, .. } => Ok(references),
            _ => Err("Solana references not available for this metadata type".into()),
        }
    }

    pub fn get_message_bytes(&self) -> Result<String, Box<dyn std::error::Error + Send + Sync>> {
        match self {
            TransactionLoadMetadata::Sui { message_bytes, .. } => Ok(message_bytes.clone()),
            _ => Err("Message bytes not available for this metadata type".into()),
        }
    }

    pub fn get_chain_id_u64(&self) -> Result<u64, Box<dyn std::error::Error + Send + Sync>> {
        self.get_chain_id()?.parse::<u64>().map_err(|error| error.to_string().into())
    }

    pub fn get_contract_call(&self) -> Result<&ContractCallData, Box<dyn std::error::Error + Send + Sync>> {
        match self {
            TransactionLoadMetadata::Evm { contract_call: Some(cc), .. } => Ok(cc),
            _ => Err("Contract call not available for this metadata type".into()),
        }
    }

    pub fn get_hyperliquid_order(&self) -> Result<&HyperliquidOrder, Box<dyn std::error::Error + Send + Sync>> {
        match self {
            TransactionLoadMetadata::Hyperliquid { order: Some(order) } => Ok(order),
            _ => Err("Hyperliquid order not available for this metadata type".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_with_nonce_after_pending() {
        assert_eq!(TransactionLoadMetadata::mock_evm(5, 1).with_nonce_after_pending(&[]).get_sequence().unwrap(), 5);
        assert_eq!(
            TransactionLoadMetadata::mock_evm(5, 1).with_nonce_after_pending(&[5]).get_sequence().unwrap(),
            6,
            "a send the network has not mined yet keeps its nonce"
        );
        assert_eq!(TransactionLoadMetadata::mock_evm(5, 1).with_nonce_after_pending(&[6, 5]).get_sequence().unwrap(), 7);
        assert_eq!(
            TransactionLoadMetadata::mock_evm(5, 1).with_nonce_after_pending(&[6]).get_sequence().unwrap(),
            5,
            "a free nonce below a pending one fills the gap instead of stacking past it"
        );
        assert_eq!(TransactionLoadMetadata::mock_evm(8, 1).with_nonce_after_pending(&[5]).get_sequence().unwrap(), 8, "a mined send leaves the network's nonce");
    }

    #[test]
    fn transaction_load_metadata_accessors() {
        let metadata = TransactionLoadMetadata::Hyperliquid {
            order: Some(HyperliquidOrder {
                approve_agent_required: true,
                approve_referral_required: false,
                approve_builder_required: true,
                unified_account_switch: None,
                builder_fee_bps: 10,
                agent_name: "gemwallet_agent".into(),
                agent_address: "0xagent".into(),
                agent_private_key: Arc::new(AgentPrivateKey::new("0xkey".into())),
            }),
        };

        assert_eq!(format!("{metadata:?}").matches("0xkey").count(), 0);
        let order = metadata.get_hyperliquid_order().unwrap();
        assert_eq!(order.builder_fee_bps, 10);
        assert_eq!(order.agent_address, "0xagent");
        assert_eq!(format!("{:?}", order.agent_private_key), "AgentPrivateKey([REDACTED])");
        assert_eq!(order.agent_private_key.key(), "0xkey");

        assert_eq!(TransactionLoadMetadata::None.get_hyperliquid_order().unwrap_err().to_string(), "Hyperliquid order not available for this metadata type");

        let metadata = TransactionLoadMetadata::Solana {
            sender_token_address: None,
            recipient_token_address: None,
            token_program: Some(SolanaTokenProgramId::Token2022),
            nft: None,
            block_hash: "block_hash".into(),
            references: vec![],
            is_destination_address_exist: Some(false),
        };
        assert_eq!(metadata.get_solana_token_program_id().unwrap(), Some(SolanaTokenProgramId::Token2022));
        assert!(!metadata.get_is_destination_address_exist().unwrap());
        assert_eq!(
            TransactionLoadMetadata::None.get_solana_token_program_id().unwrap_err().to_string(),
            "Solana token program not available for this metadata type"
        );
    }
}
