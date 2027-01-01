use chain_primitives::checksum_address;
use gem_ton::Address as TonAddress;
use primitives::{Address, BITCOINCASH_PREFIX, Chain, ChainType};

pub fn parse_address(address: &str, chain: Chain) -> Option<String> {
    validate_address(address, chain).then(|| checksum_address(address, chain))
}

pub fn is_derived_address(address: &str, chain: Chain) -> bool {
    match chain {
        Chain::Aptos => full_aptos_address(address).is_some_and(|address| validate_address(&address, chain)),
        _ => parse_address(address, chain).as_deref() == Some(address),
    }
}

pub fn standard_address(address: &str, chain: Chain) -> Option<String> {
    match chain.chain_type() {
        ChainType::Aptos => full_aptos_address(address),
        ChainType::Ton => TonAddress::try_parse(address).map(|address| address.encode_non_bounceable()),
        ChainType::Bitcoin => Some(address.strip_prefix(BITCOINCASH_PREFIX).unwrap_or(address).to_string()),
        ChainType::Ethereum
        | ChainType::HyperCore
        | ChainType::Solana
        | ChainType::Cosmos
        | ChainType::Tron
        | ChainType::Sui
        | ChainType::Xrp
        | ChainType::Near
        | ChainType::Stellar
        | ChainType::Algorand
        | ChainType::Polkadot
        | ChainType::Cardano => Some(address.to_string()),
    }
}

fn full_aptos_address(address: &str) -> Option<String> {
    let hex = address.strip_prefix("0x").filter(|hex| !hex.is_empty())?;
    Some(format!("0x{hex:0>64}"))
}

pub fn validate_address(address: &str, chain: Chain) -> bool {
    let address = address.trim();
    match chain.chain_type() {
        ChainType::Ethereum | ChainType::HyperCore => gem_evm::validate_address(address),
        ChainType::Solana => gem_solana::SolanaAddress::is_valid(address),
        ChainType::Cosmos => gem_cosmos::address::CosmosAddress::is_valid_for_chain(address, chain),
        ChainType::Ton => TonAddress::is_valid(address),
        ChainType::Tron => gem_tron::address::TronAddress::is_valid(address),
        ChainType::Aptos => gem_aptos::AccountAddress::is_valid(address),
        ChainType::Sui => gem_sui::address::SuiAddress::is_valid(address),
        ChainType::Near => gem_near::is_valid_address(address),
        ChainType::Stellar => gem_stellar::StellarAddress::is_valid(address),
        ChainType::Algorand => gem_algorand::AlgorandAddress::is_valid(address),
        ChainType::Xrp => gem_xrp::XrpAddress::is_valid(address),
        ChainType::Polkadot => gem_polkadot::PolkadotAddress::is_valid(address),
        ChainType::Bitcoin => gem_bitcoin::BitcoinAddress::is_valid_for_chain(address, chain),
        ChainType::Cardano => gem_cardano::validate_address(address),
    }
}

#[cfg(test)]
mod tests {
    use gem_derivation::derive_accounts_from_mnemonic;
    use primitives::testkit::ABANDON_PHRASE;
    use primitives::testkit::signer_mock::{TEST_EVM_RECIPIENT, TEST_PRIVATE_KEY_SOLANA_ADDRESS, TEST_TON_SENDER};
    use strum::IntoEnumIterator;

    use super::*;

    #[test]
    fn test_is_derived_address_on_every_chain() {
        let accounts = derive_accounts_from_mnemonic(ABANDON_PHRASE, Chain::iter().collect()).unwrap();

        assert_eq!(accounts.len(), Chain::iter().count());
        for account in accounts {
            assert!(is_derived_address(&account.address, account.chain), "{} {}", account.chain, account.address);
        }
    }

    #[test]
    fn test_crafted_text_is_invalid_on_every_chain() {
        for chain in Chain::iter() {
            for address in ["", "..", "../admin", "a/b", "a?b=c", "a%2Fb", "a\0b", "a\r\nb"] {
                assert!(!validate_address(address, chain), "{chain} {address:?}");
            }
        }
    }

    #[test]
    fn test_is_derived_address() {
        let short_aptos = "0x638761ddc13e58b60aaa6f817fca9984b795f238fa46778e03af6859d72bc3d";

        assert!(is_derived_address(TEST_EVM_RECIPIENT, Chain::Ethereum));
        assert!(is_derived_address(short_aptos, Chain::Aptos));
        for (address, chain) in [
            ("", Chain::Ethereum),
            ("random", Chain::Ethereum),
            (&TEST_EVM_RECIPIENT.to_lowercase(), Chain::Ethereum),
            (&TEST_EVM_RECIPIENT.replacen('B', "b", 1), Chain::Ethereum),
            (&TEST_EVM_RECIPIENT[2..], Chain::Ethereum),
            (&format!(" {TEST_EVM_RECIPIENT}"), Chain::Ethereum),
            (TEST_PRIVATE_KEY_SOLANA_ADDRESS, Chain::Ethereum),
            (TEST_EVM_RECIPIENT, Chain::Solana),
            ("0x", Chain::Aptos),
            (&format!("{short_aptos}00"), Chain::Aptos),
        ] {
            assert!(!is_derived_address(address, chain), "{chain} {address}");
        }
    }

    #[test]
    fn test_standard_address() {
        let ton = TonAddress::try_parse(TEST_TON_SENDER).unwrap();
        let bitcoin_cash = "qpzl3jxkzgvfd9flnd26leud5duv795fnv7vuaha70";

        for (address, chain, standard) in [
            (TEST_EVM_RECIPIENT, Chain::Ethereum, Some(TEST_EVM_RECIPIENT.to_string())),
            ("0x1", Chain::Aptos, Some(format!("0x{:0>64}", 1))),
            ("0x", Chain::Aptos, None),
            (&ton.encode_bounceable(), Chain::Ton, Some(ton.encode_non_bounceable())),
            (&ton.encode_raw(), Chain::Ton, Some(ton.encode_non_bounceable())),
            ("invalid", Chain::Ton, None),
            (&format!("{BITCOINCASH_PREFIX}{bitcoin_cash}"), Chain::BitcoinCash, Some(bitcoin_cash.to_string())),
        ] {
            assert_eq!(standard_address(address, chain), standard, "{chain} {address}");
        }
        for account in derive_accounts_from_mnemonic(ABANDON_PHRASE, Chain::iter().collect()).unwrap() {
            assert_eq!(standard_address(&account.address, account.chain), Some(account.address), "{}", account.chain);
        }
    }

    #[test]
    fn test_parse_address() {
        for address in [TEST_EVM_RECIPIENT, &TEST_EVM_RECIPIENT.to_lowercase(), &format!(" {TEST_EVM_RECIPIENT}")] {
            assert_eq!(parse_address(address, Chain::Ethereum).as_deref(), Some(TEST_EVM_RECIPIENT), "{address}");
        }
        for (address, chain) in [("random", Chain::Ethereum), (&TEST_EVM_RECIPIENT.replacen('B', "b", 1), Chain::Ethereum), (TEST_EVM_RECIPIENT, Chain::Sui)] {
            assert_eq!(parse_address(address, chain), None, "{chain} {address}");
        }
    }

    #[test]
    fn test_chain_address_validation() {
        assert!(validate_address("0x5615e8ab93b9d695b6d4d6545f7792aa59e1069a", Chain::Ethereum));
        assert!(!validate_address("0X5615e8ab93b9d695b6d4d6545f7792aa59e1069a", Chain::Ethereum));
        assert!(validate_address("cosmos1h3laqcrmul79zwtw6j63ncsl0adfj07wgupylj", Chain::Cosmos));
        assert!(validate_address("GvhwZwtV32kYUXUw965CUM3KGPdtBsDwPVpi92brY5R2", Chain::Solana));
        assert!(validate_address("rnBFvgZphmN39GWzUJeUitaP22Fr9be75H", Chain::Xrp));
        assert!(!validate_address("rnBFvgZphmN39GWzUJeUitaP22Fr9be75J", Chain::Xrp));
        assert!(validate_address("h3rman.near", Chain::Near));
        assert!(validate_address("0x85f17cf997934a597031b2e18a9ab6ebd4b9f6a4", Chain::Near));
        assert!(validate_address("0x6467997d9c3a5bc9f714e17a168984595ce9bec7350645713a1fe7983a7f5fcc", Chain::Aptos));
        assert!(!validate_address("0x5615e8ab93b9d695b6d4d6545f7792aa59e1069a", Chain::Aptos));
        assert!(validate_address("UQAzoUpalAaXnVm5MoiYWRZguLFzY0KxFjLv3MkRq5BXz3VV", Chain::Ton));
        assert!(validate_address("15e6w4u9nH4Tb9HdJco2Zua4y5DpHb1hHXBKBGkUrLMTpuXo", Chain::Polkadot));
        assert!(!validate_address("15e6w4u9nH4Tb9HdJco2Zua4y5DpHb1hHXBKBGkUrLMTpuXj", Chain::Polkadot));
        assert!(validate_address("bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4", Chain::Bitcoin));
        assert!(!validate_address("bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4", Chain::Litecoin));
        assert!(validate_address("qpzl3jxkzgvfd9flnd26leud5duv795fnv7vuaha70", Chain::BitcoinCash));
        assert!(validate_address("bitcoincash:qpzl3jxkzgvfd9flnd26leud5duv795fnv7vuaha70", Chain::BitcoinCash));
        assert!(validate_address("addr1q8043m5heeaydnvtmmkyuhe6qv5havvhsf0d26q3jygsspxlyfpyk6yqkw0yhtyvtr0flekj84u64az82cufmqn65zdsylzk23", Chain::Cardano));
        assert!(!validate_address("addr_test1qr4p6f6mm0q9kfyyd9u30umk9cc6gk0nxu25k5rsc4fp7ls7k0qqxslcwwj4gvn4yfmdyrfgwjt3ztuz4zpy4242u0m95r0n", Chain::Cardano));
    }
}
