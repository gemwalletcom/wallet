use super::{
    constants::{MAYAN_MCTP, MAYAN_MCTP_PROGRAM_ID},
    model::{MayanFastMctpQuote, MayanMctpQuote, MayanMonoChainQuote, MayanQuote, MayanQuoteCommon, MayanSwiftQuote, MayanToken, SolanaClientSwap},
    wormhole_chain::WormholeChain,
};
use gem_solana::Instruction;
use gem_solana::models::{SolanaAccountMeta, SolanaInstruction};
use primitives::asset_constants::{BASE_USDC_TOKEN_ID, SOLANA_USDC_TOKEN_ID, SUI_USDC_TOKEN_ID};

pub fn mock_solana_instruction(instruction: Instruction) -> SolanaInstruction {
    SolanaInstruction {
        program_id: instruction.program_id.to_string(),
        accounts: instruction
            .accounts
            .into_iter()
            .map(|account| SolanaAccountMeta {
                pubkey: account.pubkey.to_string(),
                is_signer: account.is_signer,
                is_writable: account.is_writable,
            })
            .collect(),
        data: gem_encoding::encode_base64(&instruction.data),
    }
}

impl SolanaClientSwap {
    pub fn mock_usdt() -> Self {
        serde_json::from_str(include_str!("test/solana_client_swap_usdt_jupiter.json")).unwrap()
    }

    pub fn mock_sol() -> Self {
        serde_json::from_str(include_str!("test/solana_client_swap_sol_jupiter.json")).unwrap()
    }
}

impl MayanMctpQuote {
    pub fn mock() -> Self {
        Self {
            common: MayanQuoteCommon {
                effective_amount_in64: "1000000".to_string(),
                from_token: MayanToken {
                    contract: SUI_USDC_TOKEN_ID.to_string(),
                    w_chain_id: 21,
                    decimals: 6,
                    verified_address: Some("0x0000000000000000000000000000000000000000000000000000000000000001".to_string()),
                    currency_id: None,
                },
                from_chain: "sui".to_string(),
                ..Default::default()
            },
            mctp_input_contract: Some(SUI_USDC_TOKEN_ID.to_string()),
            mctp_verified_input_address: Some("0x0000000000000000000000000000000000000000000000000000000000000002".to_string()),
            mctp_input_treasury: Some("0x0000000000000000000000000000000000000000000000000000000000000003".to_string()),
            ..Default::default()
        }
    }

    pub fn mock_solana_to_sui() -> Self {
        Self {
            common: MayanQuoteCommon {
                effective_amount_in64: "1000000".to_string(),
                min_amount_out: serde_json::json!(0.7996),
                gas_drop: serde_json::json!(0),
                eta_seconds: 60,
                from_token: MayanToken {
                    contract: SOLANA_USDC_TOKEN_ID.to_string(),
                    w_chain_id: 1,
                    decimals: 6,
                    verified_address: None,
                    currency_id: None,
                },
                to_token: MayanToken {
                    contract: SUI_USDC_TOKEN_ID.to_string(),
                    w_chain_id: 21,
                    decimals: 6,
                    verified_address: Some("0x69b7a7c3c200439c1b5f3b19d7d495d5966d5f08de66c69276152f8db3992ec6".to_string()),
                    currency_id: None,
                },
                from_chain: WormholeChain::Solana.as_ref().to_string(),
                to_chain: WormholeChain::Sui.as_ref().to_string(),
                slippage_bps: 0,
                deadline64: Some("1779326929".to_string()),
                referrer_bps: Some(50),
                expected_amount_out_base_units: Some("799600".to_string()),
                expected_amount_out: serde_json::json!(0.7996),
                max_swap_accounts: None,
                max_swap_data_length: None,
            },
            min_middle_amount: Some(serde_json::json!(1)),
            has_auction: Some(false),
            cheaper_chain: Some(WormholeChain::Sui.as_ref().to_string()),
            bridge_fee: Some(serde_json::json!(0)),
            redeem_relayer_fee: Some(serde_json::json!(0.2004)),
            mctp_input_contract: Some(SOLANA_USDC_TOKEN_ID.to_string()),
            mctp_mayan_contract: Some(MAYAN_MCTP_PROGRAM_ID.to_string()),
            solana_relayer_fee64: Some("179182".to_string()),
            suggested_priority_fee: Some(30000),
            ..Default::default()
        }
    }
}

impl MayanFastMctpQuote {
    pub fn mock() -> Self {
        Self {
            common: MayanQuoteCommon {
                effective_amount_in64: "1000000".to_string(),
                min_amount_out: serde_json::json!(0.9),
                gas_drop: serde_json::json!(0),
                eta_seconds: 20,
                from_token: MayanToken {
                    contract: SOLANA_USDC_TOKEN_ID.to_string(),
                    w_chain_id: 1,
                    decimals: 6,
                    verified_address: None,
                    currency_id: None,
                },
                to_token: MayanToken {
                    contract: BASE_USDC_TOKEN_ID.to_string(),
                    w_chain_id: 30,
                    decimals: 6,
                    verified_address: None,
                    currency_id: None,
                },
                from_chain: "solana".to_string(),
                to_chain: "base".to_string(),
                slippage_bps: 50,
                deadline64: Some("1779326929".to_string()),
                referrer_bps: Some(50),
                expected_amount_out_base_units: Some("900000".to_string()),
                expected_amount_out: serde_json::json!(0.9),
                max_swap_accounts: None,
                max_swap_data_length: None,
            },
            fast_mctp_input_contract: Some(SOLANA_USDC_TOKEN_ID.to_string()),
            fast_mctp_mayan_contract: Some(MAYAN_MCTP.to_string()),
            fast_mctp_min_finality: Some(1000),
            circle_max_fee64: Some("500".to_string()),
            redeem_relayer_fee: Some(serde_json::json!(0.1)),
            redeem_relayer_fee64: Some("1000".to_string()),
            refund_relayer_fee64: Some("2000".to_string()),
            solana_relayer_fee64: Some("179182".to_string()),
            ..Default::default()
        }
    }

    pub fn mock_evm() -> Self {
        let route: MayanQuote = serde_json::from_str(include_str!("test/quote_base_to_arbitrum_usdt_fast_mctp_order.json")).unwrap();
        route.as_fast_mctp().unwrap().clone()
    }

    pub fn mock_evm_bridge() -> Self {
        let route: MayanQuote = serde_json::from_str(include_str!("test/quote_base_to_arbitrum_fast_mctp_bridge.json")).unwrap();
        route.as_fast_mctp().unwrap().clone()
    }

    pub fn mock_evm_to_sui() -> Self {
        let mut route = Self::mock_evm();
        route.common.to_token = MayanToken {
            contract: SUI_USDC_TOKEN_ID.to_string(),
            w_chain_id: 21,
            decimals: 6,
            verified_address: Some("0x69b7a7c3c200439c1b5f3b19d7d495d5966d5f08de66c69276152f8db3992ec6".to_string()),
            currency_id: Some("0x75cfbbf8c962d542e99a1d15731e6069f60a00db895407785b15d14f606f2b4a".to_string()),
        };
        route.common.to_chain = WormholeChain::Sui.as_ref().to_string();
        route
    }

    pub fn mock_sui() -> Self {
        let route: MayanQuote = serde_json::from_str(include_str!("test/sui_to_base_fast_mctp.json")).unwrap();
        route.as_fast_mctp().unwrap().clone()
    }
}

impl MayanMonoChainQuote {
    pub fn mock() -> Self {
        let route: MayanQuote = serde_json::from_str(include_str!("test/quote_hyperevm_to_hypercore_mono_chain.json")).unwrap();
        route.as_mono_chain().unwrap().clone()
    }
}

impl MayanSwiftQuote {
    pub fn mock() -> Self {
        let route: MayanQuote = serde_json::from_str(include_str!("test/swift_quote_evm_to_solana.json")).unwrap();
        route.as_swift().unwrap().clone()
    }
}
