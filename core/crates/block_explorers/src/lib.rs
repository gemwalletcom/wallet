mod explorers;

use primitives::{AssetId, Chain, EVMChain, SwapProvider};

use crate::explorers::{
    AcrossScan, AlgorandAllo, AlgorandPera, BlockScout, BlockVision, Blocksec, BridgersScan, CardanoScan, ChainflipScan, EtherScan, Explorer, Hydromancer, HyperliquidExplorer, HypurrScan, MantleExplorer, MayaScan, MayanScan, Metadata,
    NearBlocks, NearIntents, OkxExplorer, RelayScan, RouteScan, RuneScan, SkipExplorer, SubScan, SwapsXyzScan, TempoExplorer, TonScan, TronScan, Viewblock, XrpScan, ZkSync, aptos, blockchair, mempool, mintscan, solana, stellar_expert, sui,
    threexpl, ton,
};

#[derive(Debug, Default, Clone)]
pub struct ExplorerInput {
    pub hash: String,
    pub recipient: Option<String>,
    pub memo: Option<String>,
}

impl<T: Into<String>> From<T> for ExplorerInput {
    fn from(hash: T) -> Self {
        Self {
            hash: hash.into(),
            recipient: None,
            memo: None,
        }
    }
}

pub trait BlockExplorer: Send + Sync {
    fn name(&self) -> String;
    fn get_tx_url(&self, hash: &str) -> String;
    fn get_address_url(&self, address: &str) -> String;
    fn get_token_url(&self, _asset_id: &AssetId) -> Option<String> {
        None
    }
    fn get_nft_url(&self, _contract: &str, _token_id: &str) -> Option<String> {
        None
    }
    fn get_validator_url(&self, _validator: &str) -> Option<String> {
        None
    }

    fn get_swap_tx_url(&self, input: &ExplorerInput) -> String {
        self.get_tx_url(&input.hash)
    }

    fn has_transaction(&self, transaction_id: &str) -> bool {
        !transaction_id.is_empty()
    }
}

pub fn get_transaction_explorer(chain: Chain, provider: Option<SwapProvider>, name: &str) -> Box<dyn BlockExplorer> {
    provider.and_then(|provider| swap_explorer(provider, chain)).unwrap_or_else(|| get_block_explorer(chain, name))
}

pub fn get_transaction_url(chain: Chain, provider: Option<SwapProvider>, input: impl Into<ExplorerInput>) -> Option<String> {
    let explorer = get_transaction_explorer(chain, provider, "");
    let input = input.into();
    explorer.has_transaction(&input.hash).then(|| explorer.get_swap_tx_url(&input))
}

pub fn get_block_explorer(chain: Chain, name: &str) -> Box<dyn BlockExplorer> {
    let mut explorers = get_block_explorers(chain);
    let index = explorers.iter().position(|explorer| explorer.name() == name).unwrap_or_default();
    explorers.swap_remove(index)
}

pub fn get_block_explorers(chain: Chain) -> Vec<Box<dyn BlockExplorer>> {
    match chain {
        Chain::Bitcoin => vec![blockchair::new_bitcoin(), mempool::new(), threexpl::new_bitcoin()],
        Chain::BitcoinCash => vec![blockchair::new_bitcoin_cash(), threexpl::new_bitcoin_cash()],
        Chain::Litecoin => vec![blockchair::new_litecoin(), threexpl::new_litecoin()],
        Chain::Doge => vec![blockchair::new_doge(), threexpl::new_doge()],
        Chain::Dash => vec![blockchair::new_dash(), Explorer::boxed(Metadata::new("Dash Explorer", "https://explorer.dash.org/insight"))],
        Chain::Zcash => vec![threexpl::new_zcash(), blockchair::new_zcash(), Explorer::boxed(Metadata::new("ZecBlock", "https://zecblock.com"))],

        Chain::Ethereum => vec![EtherScan::boxed(EVMChain::Ethereum), blockchair::new_ethereum(), Blocksec::new_ethereum()],
        Chain::SmartChain => vec![EtherScan::boxed(EVMChain::SmartChain), blockchair::new_bnb(), Blocksec::new_bsc()],
        Chain::Polygon => vec![EtherScan::boxed(EVMChain::Polygon), blockchair::new_polygon(), Blocksec::new_polygon()],
        Chain::Arbitrum => vec![EtherScan::boxed(EVMChain::Arbitrum), blockchair::new_arbitrum(), Blocksec::new_arbitrum()],
        Chain::Optimism => vec![EtherScan::boxed(EVMChain::Optimism), blockchair::new_optimism(), Blocksec::new_optimism()],
        Chain::Base => vec![EtherScan::boxed(EVMChain::Base), blockchair::new_base(), Blocksec::new_base()],
        Chain::AvalancheC => vec![EtherScan::boxed(EVMChain::AvalancheC), RouteScan::new_avax(), blockchair::new_avalanche()],
        Chain::OpBNB => vec![EtherScan::boxed(EVMChain::OpBNB), blockchair::new_opbnb()],
        Chain::Fantom => vec![EtherScan::boxed(EVMChain::Fantom), blockchair::new_fantom()],
        Chain::Gnosis => vec![EtherScan::boxed(EVMChain::Gnosis), blockchair::new_gnosis()],
        Chain::Manta => vec![BlockScout::new_manta()],
        Chain::Blast => vec![EtherScan::boxed(EVMChain::Blast)],
        Chain::Linea => vec![EtherScan::boxed(EVMChain::Linea), blockchair::new_linea()],
        Chain::Celo => vec![BlockScout::new_celo(), EtherScan::boxed(EVMChain::Celo)],
        Chain::ZkSync => vec![ZkSync::boxed(), EtherScan::boxed(EVMChain::ZkSync)],
        Chain::World => vec![EtherScan::boxed(EVMChain::World)],
        Chain::Plasma => vec![EtherScan::boxed(EVMChain::Plasma)],
        Chain::Solana => vec![solana::new_solscan(), solana::new_solana_fm(), blockchair::new_solana()],
        Chain::Thorchain => vec![RuneScan::boxed(), Viewblock::boxed()],
        Chain::Mayachain => vec![MayaScan::boxed()],

        Chain::Cosmos => vec![mintscan::new_cosmos()],
        Chain::Osmosis => vec![mintscan::new_osmosis()],
        Chain::Celestia => vec![mintscan::new_celestia()],
        Chain::Injective => vec![mintscan::new_injective()],
        Chain::Sei => vec![mintscan::new_sei()],
        Chain::SeiEvm => vec![Explorer::boxed(Metadata::with_token("Seiscan", "https://seiscan.io"))],
        Chain::Noble => vec![mintscan::new_noble()],
        Chain::Mantle => vec![MantleExplorer::boxed(), EtherScan::boxed(EVMChain::Mantle)],

        Chain::Ton => vec![ton::new_ton_viewer(), TonScan::boxed(), blockchair::new_ton()],
        Chain::Tron => vec![TronScan::boxed(), blockchair::new_tron()],
        Chain::Xrp => vec![XrpScan::boxed(), blockchair::new_xrp()],
        Chain::Aptos => vec![aptos::new_aptos_explorer(), blockchair::new_aptos()],
        Chain::Sui => vec![sui::new_sui_scan(), BlockVision::new_sui()],
        Chain::Near => vec![NearBlocks::boxed()],
        Chain::Stellar => vec![stellar_expert::new(), blockchair::new_stellar()],
        Chain::Sonic => vec![EtherScan::boxed(EVMChain::Sonic), RouteScan::new_sonic()],
        Chain::Algorand => vec![AlgorandAllo::boxed(), AlgorandPera::boxed()],
        Chain::Polkadot => vec![SubScan::new_polkadot(), blockchair::new_polkadot()],
        Chain::Cardano => vec![CardanoScan::boxed()],
        Chain::Abstract => vec![EtherScan::boxed(EVMChain::Abstract)],
        Chain::Berachain => vec![EtherScan::boxed(EVMChain::Berachain)],
        Chain::Ink => vec![RouteScan::new_ink(), BlockScout::new_ink(), OkxExplorer::new_ink()],
        Chain::Unichain => vec![EtherScan::boxed(EVMChain::Unichain)],
        Chain::Hyperliquid => vec![EtherScan::boxed(EVMChain::Hyperliquid)],
        Chain::HyperCore => vec![HypurrScan::boxed(), HyperliquidExplorer::boxed(), Hydromancer::boxed()],
        Chain::Monad => vec![EtherScan::boxed(EVMChain::Monad), BlockVision::new_monad()],
        Chain::XLayer => vec![OkxExplorer::new_xlayer()],
        Chain::Robinhood => vec![EtherScan::boxed(EVMChain::Robinhood), BlockScout::new_robinhood()],
        Chain::Stable => vec![EtherScan::boxed(EVMChain::Stable)],
        Chain::Tempo => vec![TempoExplorer::boxed()],
        Chain::Arc => vec![BlockScout::new_arc(), EtherScan::boxed(EVMChain::Arc)],
    }
}

fn swap_explorer(provider: SwapProvider, chain: Chain) -> Option<Box<dyn BlockExplorer>> {
    match provider {
        SwapProvider::Mayan => Some(MayanScan::boxed()),
        SwapProvider::Thorchain => Some(RuneScan::boxed()),
        SwapProvider::Mayachain => Some(MayaScan::boxed()),
        SwapProvider::Across => Some(AcrossScan::boxed()),
        SwapProvider::Chainflip => match chain {
            Chain::Polkadot => None,
            _ => Some(ChainflipScan::boxed()),
        },
        SwapProvider::NearIntents => Some(NearIntents::boxed()),
        SwapProvider::Relay => Some(RelayScan::boxed()),
        SwapProvider::Squid => Some(SkipExplorer::boxed(chain)),
        SwapProvider::SwapsXyz => Some(SwapsXyzScan::boxed()),
        SwapProvider::Bridgers => Some(BridgersScan::boxed()),
        SwapProvider::UniswapV3
        | SwapProvider::UniswapV4
        | SwapProvider::PancakeswapV3
        | SwapProvider::Panora
        | SwapProvider::Jupiter
        | SwapProvider::Okx
        | SwapProvider::Oku
        | SwapProvider::Wagmi
        | SwapProvider::CetusClmm
        | SwapProvider::StonfiV2
        | SwapProvider::Aerodrome
        | SwapProvider::Hyperliquid
        | SwapProvider::HyperliquidBridge
        | SwapProvider::Orca
        | SwapProvider::RaydiumClmm
        | SwapProvider::Hyperion
        | SwapProvider::Dedust
        | SwapProvider::PumpSwap
        | SwapProvider::MeteoraDammV2
        | SwapProvider::SunswapV3
        | SwapProvider::StellarDex
        | SwapProvider::DeepbookV3
        | SwapProvider::Aero
        | SwapProvider::XrpLedger => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_block_explorer() {
        assert_eq!(get_block_explorer(Chain::Ethereum, "Blockchair").name(), "Blockchair");
        assert_eq!(get_block_explorer(Chain::Ethereum, "Unknown").name(), "Etherscan");
        assert_eq!(get_block_explorer(Chain::Ethereum, "").name(), "Etherscan");

        assert_eq!(get_block_explorer(Chain::Bitcoin, "").name(), "Blockchair");
        assert_eq!(get_block_explorer(Chain::Bitcoin, "Mempool").name(), "Mempool");
        assert_eq!(get_block_explorer(Chain::Dash, "").name(), "Blockchair");
        assert_eq!(get_block_explorer(Chain::Dash, "Dash Explorer").name(), "Dash Explorer");
        assert_eq!(get_block_explorer(Chain::Zcash, "").name(), "3xpl");
        assert_eq!(get_block_explorer(Chain::Zcash, "ZecBlock").get_tx_url("transaction_id"), "https://zecblock.com/tx/transaction_id");
        assert_eq!(get_block_explorer(Chain::Zcash, "ZecBlock").get_address_url("address"), "https://zecblock.com/address/address");
        assert_eq!(get_block_explorer(Chain::Ton, "").name(), "TonViewer");
        assert_eq!(get_block_explorer(Chain::Ton, "Tonscan").name(), "Tonscan");
        assert_eq!(get_block_explorer(Chain::Solana, "").name(), "Solscan");
        assert_eq!(get_block_explorer(Chain::Solana, "SolanaFM").name(), "SolanaFM");
        assert_eq!(get_block_explorer(Chain::Sui, "").name(), "SuiScan");
        assert_eq!(get_block_explorer(Chain::Sui, "SuiVision").name(), "SuiVision");
        assert_eq!(get_block_explorer(Chain::Aptos, "").name(), "AptosExplorer");
        assert_eq!(get_block_explorer(Chain::Aptos, "AptosScan").name(), "AptosExplorer");
        assert_eq!(get_block_explorer(Chain::Cosmos, "").name(), "Mintscan");
        assert_eq!(get_block_explorer(Chain::Noble, "").name(), "Mintscan");
        assert_eq!(get_block_explorer(Chain::Tron, "").name(), "TRONSCAN");
        assert_eq!(get_block_explorer(Chain::Thorchain, "").name(), "RuneScan");
    }

    #[test]
    fn test_get_transaction_url() {
        let near_intents = Some(SwapProvider::NearIntents);
        let deposit = ExplorerInput {
            hash: "hash".to_string(),
            recipient: Some("deposit".to_string()),
            memo: Some("123".to_string()),
        };

        assert_eq!(get_transaction_url(Chain::Ethereum, None, "0xhash"), Some("https://etherscan.io/tx/0xhash".to_string()));
        assert_eq!(get_transaction_url(Chain::Ethereum, None, ""), None);
        assert_eq!(get_transaction_url(Chain::Ethereum, Some(SwapProvider::UniswapV4), "0xhash"), Some("https://etherscan.io/tx/0xhash".to_string()));
        assert_eq!(get_transaction_url(Chain::Ethereum, Some(SwapProvider::Thorchain), "0xhash"), Some("https://runescan.io/tx/hash".to_string()));
        assert_eq!(
            get_transaction_url(Chain::Stellar, near_intents, deposit),
            Some("https://explorer.near-intents.org/transactions/deposit?depositMemo=123".to_string())
        );
        assert_eq!(get_transaction_url(Chain::HyperCore, None, "0xhash:327271591086"), Some("https://hypurrscan.io/tx/0xhash".to_string()));
        assert_eq!(get_transaction_url(Chain::HyperCore, None, "signedOrder:0xsigner:1790829872053:327271591086"), None);
        assert_eq!(get_transaction_url(Chain::HyperCore, None, "action:cWithdraw:100:1790829872053"), None);
    }

    #[test]
    fn test_swap_explorer() {
        let near_intents = swap_explorer(SwapProvider::NearIntents, Chain::Near).unwrap();
        let recipient = "aec8de30ed03c5e6f9d0dc90ae39d865f1b4f6f77c990f2ad16c93e873ea67de";
        let input = ExplorerInput {
            recipient: Some(recipient.to_string()),
            memo: Some("48694126".to_string()),
            ..Default::default()
        };

        assert_eq!(
            swap_explorer(SwapProvider::Thorchain, Chain::Thorchain)
                .unwrap()
                .get_swap_tx_url(&"0x0299923c9a0a40e3a296058ac2c5c3a7b41f91803ea36ad9645492ccca0f8631".into()),
            "https://runescan.io/tx/0299923c9a0a40e3a296058ac2c5c3a7b41f91803ea36ad9645492ccca0f8631"
        );
        assert_eq!(
            swap_explorer(SwapProvider::Mayan, Chain::Solana)
                .unwrap()
                .get_swap_tx_url(&"0x56acc6a58fc0bdd9e9be5cc2a3ff079b91b933f562cf0fe760f1d8d6b76f4876".into()),
            "https://explorer.mayan.finance/tx/0x56acc6a58fc0bdd9e9be5cc2a3ff079b91b933f562cf0fe760f1d8d6b76f4876"
        );
        assert_eq!(swap_explorer(SwapProvider::Across, Chain::Tron).unwrap().name(), "Across");
        assert_eq!(near_intents.name(), "NEAR Intents");
        assert_eq!(near_intents.get_swap_tx_url(&input), format!("https://explorer.near-intents.org/transactions/{recipient}?depositMemo=48694126"));
    }

    #[test]
    fn test_chainflip_explorer() {
        assert_eq!(swap_explorer(SwapProvider::Chainflip, Chain::Solana).unwrap().name(), "Chainflip");
        assert!(swap_explorer(SwapProvider::Chainflip, Chain::Polkadot).is_none());
    }

    #[test]
    fn test_swaps_xyz_explorer() {
        let transaction_id = "0x6331c6eded7cfe4ed578e41a57855102b3fd60b3daa2c4bef992f4f5869856b4";
        for chain in [Chain::Ton, Chain::Algorand, Chain::Stellar] {
            let explorer = swap_explorer(SwapProvider::SwapsXyz, chain).unwrap();
            assert_eq!(explorer.name(), "Swaps.xyz");
            assert_eq!(explorer.get_swap_tx_url(&transaction_id.into()), format!("https://scan.swaps.xyz/transactions?search={transaction_id}"));
        }
    }
}
