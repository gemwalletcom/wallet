use crate::{Chain, ChainType};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddressFormatStyle {
    Short,
    Medium,
    Full,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AddressFormatter;

impl AddressFormatter {
    const CONNECTOR: &str = "...";
    const EDGE_CHARS: usize = 5;
    const MEDIUM_EXTRA_CHARS: usize = 2;
    const HUMAN_READABLE_SEPARATORS: [char; 2] = ['1', ':'];

    pub fn format(address: &str, chain: Option<Chain>, style: AddressFormatStyle) -> String {
        match style {
            AddressFormatStyle::Short => Self::truncate(address, chain, 0),
            AddressFormatStyle::Medium => Self::truncate(address, chain, Self::MEDIUM_EXTRA_CHARS),
            AddressFormatStyle::Full => address.to_string(),
        }
    }

    fn truncate(address: &str, chain: Option<Chain>, extra: usize) -> String {
        let leading = Self::fixed_prefix_len(address, chain) + Self::EDGE_CHARS + extra;
        let trailing = Self::EDGE_CHARS + extra;
        let chars = address.chars().collect::<Vec<_>>();
        let char_count = chars.len();

        if char_count <= leading + trailing {
            return address.to_string();
        }

        let start = chars.iter().take(leading).copied().collect::<String>();
        let end = chars.iter().skip(char_count - trailing).copied().collect::<String>();
        format!("{start}{}{end}", Self::CONNECTOR)
    }

    fn fixed_prefix_len(address: &str, chain: Option<Chain>) -> usize {
        let Some(chain) = chain else {
            return 0;
        };
        match chain.chain_type() {
            ChainType::Ethereum | ChainType::HyperCore | ChainType::Aptos | ChainType::Sui => Self::known_prefix_len(address, &["0x"]),
            ChainType::Bitcoin => Self::human_readable_prefix_len(address).unwrap_or(1),
            ChainType::Cosmos | ChainType::Cardano | ChainType::Lightning => Self::human_readable_prefix_len(address).unwrap_or(0),
            ChainType::Tron => Self::known_prefix_len(address, &["T"]),
            ChainType::Stellar => Self::known_prefix_len(address, &["G"]),
            ChainType::Xrp => Self::known_prefix_len(address, &["r"]),
            ChainType::Polkadot => Self::known_prefix_len(address, &["1"]),
            ChainType::Ton => Self::known_prefix_len(address, &["EQ", "UQ"]),
            ChainType::Solana | ChainType::Near | ChainType::Algorand => 0,
        }
    }

    fn known_prefix_len(address: &str, prefixes: &[&str]) -> usize {
        prefixes.iter().find(|prefix| address.starts_with(*prefix)).map_or(0, |prefix| prefix.len())
    }

    fn human_readable_prefix_len(address: &str) -> Option<usize> {
        let letters = address.chars().take_while(char::is_ascii_lowercase).count();
        address.chars().nth(letters).filter(|char| Self::HUMAN_READABLE_SEPARATORS.contains(char)).map(|_| letters + 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_address_formatter() {
        assert_eq!(AddressFormatter::format("0x12312321321312", Some(Chain::Ethereum), AddressFormatStyle::Short), "0x12312...21312");
        assert_eq!(AddressFormatter::format("0x12312321321312", Some(Chain::Aptos), AddressFormatStyle::Short), "0x12312...21312");
        assert_eq!(AddressFormatter::format("GLNvG5Ly4cK512oQeJqnwLftwfoPZ4skyDwZWzxorYQ9", Some(Chain::Solana), AddressFormatStyle::Short), "GLNvG...orYQ9");
        assert_eq!(
            AddressFormatter::format("bc1qx2x5cqhymfcnjtg902ky6u5t5htmt7fvqztdsm028hkrvxcl4t2sjtpd9l", Some(Chain::Bitcoin), AddressFormatStyle::Short),
            "bc1qx2x5...tpd9l"
        );
        assert_eq!(AddressFormatter::format("0x1231232221321312", Some(Chain::Ethereum), AddressFormatStyle::Medium), "0x1231232...1321312");
        assert_eq!(AddressFormatter::format("0x12313332321321312", Some(Chain::Aptos), AddressFormatStyle::Medium), "0x1231333...1321312");
        assert_eq!(AddressFormatter::format("0x1231232221321312", Some(Chain::Ethereum), AddressFormatStyle::Full), "0x1231232221321312");
        assert_eq!(AddressFormatter::format("bc1short", Some(Chain::Bitcoin), AddressFormatStyle::Short), "bc1short");
        assert_eq!(AddressFormatter::format("abcXXmiddleXXcba", Some(Chain::Solana), AddressFormatStyle::Short), "abcXX...XXcba");
        assert_eq!(
            AddressFormatter::format("bitcoincash:qqm3kh5j8ptj2y4ryglk0j83t6jkcjk7x52kgzvh4q", Some(Chain::BitcoinCash), AddressFormatStyle::Short),
            "bitcoincash:qqm3k...zvh4q"
        );
        assert_eq!(AddressFormatter::format("DMKhUaRmnxJXfDxyFguMnMjVdgvnNipFzt", Some(Chain::Doge), AddressFormatStyle::Short), "DMKhUa...ipFzt");
        assert_eq!(
            AddressFormatter::format("cosmos1tkvyjqeq204rmrrz3w4hcrs336qahsfwmugljt", Some(Chain::Cosmos), AddressFormatStyle::Short),
            "cosmos1tkvyj...ugljt"
        );
        assert_eq!(AddressFormatter::format("TJApZYJwPKuQR7tL6FmvD6jDjbYpHESZGH", Some(Chain::Tron), AddressFormatStyle::Short), "TJApZY...ESZGH");
        assert_eq!(AddressFormatter::format("EQCxE6mUtQJKFnGfaROTKOt1lZbDiiX1kCixRv7Nw2Id_sDs", Some(Chain::Ton), AddressFormatStyle::Short), "EQCxE6m...d_sDs");
    }
}
