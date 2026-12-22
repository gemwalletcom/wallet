use crate::Deployment;
pub use primitives::contract_constants::{SOLANA_MAYAN_CPI_PROXY_PROGRAM_ID as MAYAN_CPI_PROXY_PROGRAM_ID, SOLANA_MAYAN_SWIFT_V2_PROGRAM_ID as MAYAN_SWIFT_V2_PROGRAM_ID};
use primitives::{Chain, contract_constants::MAYAN_SWIFT_CONTRACT};

pub const MAYAN_FORWARDER: &str = "0x337685fdaB40D39bd02028545a4FfA7D287cC3E2";
pub const MAYAN_MCTP: &str = "0x875d6d37EC55c8cF220B9E5080717549d8Aa8EcA";
pub const MAYAN_FAST_MCTP: &str = "0xC1062b7C5Dc8E4b1Df9F200fe360cDc0eD6e7741";
pub const MAYAN_SWIFT_V2_DESTINATION: &str = "0xD78D199f8C402e7B5Cc2abE278dF0412400a3BAe";
pub const MAYAN_PROGRAM_ID: &str = "FC4eXxkyrMPTjiYUpp4EAnkmwMbQyZ6NDCh1kfLn6vsf";
pub const MAYAN_MCTP_PROGRAM_ID: &str = "dkpZqrxHFrhziEMQ931GLtfy11nFkCsfMftH9u6QwBU";
pub const MAYAN_FAST_MCTP_PROGRAM_ID: &str = "Gx9rivpS3YR8pBFwMuP6omYqVxunpLvLkNn7ubNyuZZ5";
pub const MAYAN_FEE_MANAGER_PROGRAM_ID: &str = "5VtQHnhs2pfVEr68qQsbTRwKh4JV5GTu9mBHgHFxpHeQ";
pub const MAYAN_LOOKUP_TABLE_SOLANA: &str = "Ff3yi1meWQQ19VPZMzGg6H8JQQeRudiV7QtVtyzJyoht";
pub const MAYAN_PAYLOAD_WRITER_PROGRAM_ID: &str = "DwMLtdtJqJQkHzNcrdTBuWHJByJfgpKBnvFvzyKdy3cU";
pub const HC_HYPEREVM_DEPOSIT_PROCESSOR: &str = "0x56032241c0adab58a29b13e94fb595a4bc414e33";
pub const HYPERCORE_SPOT_USDC_CONTRACT: &str = "0x000000000000000000000000000000000000ffff";
pub const SUI_MCTP_PACKAGE_ID: &str = "0xb5bd3599ec7f4ae86afd84398f6f2d862deecce965e8ace2d8d8c8108d5076df";
pub const SUI_MCTP_STATE: &str = "0xb787fe0f7530b4fd2162fa0cc92f4f6c5a97c54b4c5c55eb04ab29f4b803ac9c";
pub const SUI_MCTP_FEE_MANAGER_STATE: &str = "0xa1b4a96ce93d36dd0bbce0adc39533a07d2f32928918c80cd6fe7868320978f2";
pub const SUI_CCTP_CORE_STATE: &str = "0xf68268c3d9b1df3215f2439400c1c4ea08ac4ef4bb7d6f3ca6a2a239e17510af";
pub const SUI_CCTP_TOKEN_PACKAGE_ID: &str = "0x2aa6c5d56376c371f88a6cc42e852824994993cb9bab8d3e6450cbe3cb32b94e";
pub const SUI_CCTP_TOKEN_STATE: &str = "0x45993eecc0382f37419864992c12faee2238f5cfe22b98ad3bf455baf65c8a2f";
pub const SUI_WORMHOLE_PACKAGE_ID: &str = "0x5306f64e312b581766351c07af79c72fcb1cd25147157fdc2f8ad76de9a3fb6a";
pub const SUI_WORMHOLE_STATE: &str = "0xaeab97f96cf9877fee2883315d459552b2b921edc16d7ceac6eab944dd88919c";
pub const SUI_LOGGER_PACKAGE_ID: &str = "0x05680e9030c147b413a489f7891273acc221d49bd061c433e5771bc170fc37ac";
pub const SUI_CCTP_DENY_LIST: &str = "0x403";
pub const SUI_FAST_MCTP_PACKAGE_ID: &str = "0x1d2e4a268caf2c9a6cca996f9dfb5590b02628e8da5d5c92de89b386a3770af1";
pub const SUI_FAST_MCTP_STATE: &str = "0x8231922f490a56cec07921b9c8113577e7e54aef5cb93a156d71f83ced7095e5";
pub const SUI_CCTP_V2_CORE_STATE: &str = "0x0c067f7d325e5b60e3179712e7783534ba1556cbb3d359d8161497e37689230c";
pub const SUI_CCTP_V2_TOKEN_PACKAGE_ID: &str = "0xeb14978abfe93a37c5d5bf86a0623b923553a5f0e794daac7724f1e2fdbfb830";
pub const SUI_CCTP_V2_TOKEN_STATE: &str = "0x06fb166941cd7bc095edc019d054a753ec3f1e4c25f28f2ecc4a6cfa0a9b1167";
pub const SUI_CCTP_V2_HANDLER_PACKAGE_ID: &str = "0x185ed207c4d64fc594882ab927f9f3c6ff957aad03df8a731ba64378faeeb2bf";
pub const SUI_CCTP_V2_HANDLER_STATE: &str = "0xa32de8a6dd0178fb05f662929d55cddb69a25c26bde4b83f89e36d17ead94c41";
pub const SUI_USDC_TREASURY: &str = "0x57d6725e7a8b49a7b2a612f6bd66ab5f39fc95332ca48be421c3229d514a6de7";
pub const SDK_VERSION: &str = "15_3_0";

pub const MAYAN_MAX_SLIPPAGE_BPS: u32 = 500;
pub const HYPERCORE_USDC_SETTLED_DECIMALS: u32 = 6;
pub const MAYAN_SWAP_AND_FORWARD_GAS_LIMIT: u64 = 1_500_000;

pub const MAYAN_DEPOSIT_CONTRACTS: &[Deployment] = &[
    Deployment::new(Chain::Ethereum, MAYAN_FORWARDER),
    Deployment::new(Chain::Ethereum, MAYAN_MCTP),
    Deployment::new(Chain::Ethereum, MAYAN_SWIFT_CONTRACT),
    Deployment::new(Chain::Solana, MAYAN_CPI_PROXY_PROGRAM_ID),
    Deployment::new(Chain::Sui, SUI_MCTP_PACKAGE_ID),
    Deployment::new(Chain::Sui, SUI_FAST_MCTP_PACKAGE_ID),
];
pub const MAYAN_SEND_CONTRACTS: &[Deployment] = &[Deployment::new(Chain::Ethereum, MAYAN_FAST_MCTP), Deployment::new(Chain::Ethereum, MAYAN_SWIFT_V2_DESTINATION)];
