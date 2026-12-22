mod broadcast_providers;
mod chain_providers;
mod provider_config;
#[cfg(any(test, debug_assertions))]
pub mod testkit;

use std::{collections::HashMap, sync::Arc};

use alchemy::{AlchemyApi, alchemy_url};
use chain_traits::ChainTraits;
use everstake::{EverstakeClient, EverstakeStakingClient};
use gem_algorand::rpc::{AlgorandClient, AlgorandIndexer, AlgorandProvider};
use gem_aptos::rpc::AptosClient;
use gem_bitcoin::rpc::client::BitcoinClient;
use gem_bsc::BscStakingClient;
use gem_cardano::rpc::CardanoClient;
use gem_cosmos::rpc::client::CosmosClient;
use gem_evm::rpc::{EVMAssetBalanceProvider, EVMIndexer, EVMTransactionsByAddressProvider, EthereumClient, EthereumProvider, EtherscanClients};
use gem_hypercore::rpc::client::HyperCoreClient;
use gem_jsonrpc::client::JsonRpcClient;
use gem_monad::MonadStakingClient;
use gem_near::rpc::{NearClient, NearIndexer, NearProvider};
use gem_polkadot::rpc::{PolkadotClient, PolkadotIndexer, PolkadotProvider};
use gem_reqwest::ReqwestGrpcTransport;
use gem_reqwest::{ReqwestClient, retry_policy};
use gem_solana::rpc::{SolanaClient, SolanaProvider};
use gem_spark::provider::{KeylessSessions, LightningProvider};
use gem_stellar::rpc::client::StellarClient;
use gem_sui::rpc::{SuiClient, SuiIndexer, SuiProvider};
use gem_tempo::TempoProvider;
use gem_ton::rpc::TonClient;
use gem_tron::rpc::{TronProvider, client::TronClient, trongrid::client::TronGridClient};
use gem_xrp::rpc::XrpClient;
use gem_zcash::ZcashProvider;
use reqwest::Client;

use primitives::{BitcoinChain, Chain, ChainType, EVMChain, chain_cosmos::CosmosChain};
use settings::Settings;

pub use broadcast_providers::BroadcastProviders;
pub use chain_providers::ChainProviders;
pub use chain_traits::{TransactionFeeEstimate, TransactionFeeEstimates, TransactionIdRequest, TransactionsRequest, TransactionsResult};
pub use provider_config::ProviderConfig;

pub struct ProviderFactory {}

impl ProviderFactory {
    pub fn new_from_settings_with_user_agent(chain: Chain, settings: &Settings, user_agent: &str) -> Box<dyn ChainTraits> {
        let url = Self::get_chain_url(chain, settings);

        Self::new_provider(ProviderConfig::from_settings(chain, &url, settings), user_agent)
    }

    pub(crate) fn new_providers_with_user_agent(settings: &Settings, user_agent: &str) -> Vec<Box<dyn ChainTraits>> {
        Chain::all().iter().map(|chain| Self::new_from_settings_with_user_agent(*chain, settings, user_agent)).collect()
    }

    fn new_provider(config: ProviderConfig, user_agent: &str) -> Box<dyn ChainTraits> {
        let host = config.url.parse::<url::Url>().ok().and_then(|url| url.host_str().map(String::from)).unwrap_or_default();
        let reqwest_client = gem_reqwest::builder().retry(retry_policy(host, 3)).build().expect("Failed to build reqwest client");
        Self::build_provider(config, user_agent, reqwest_client)
    }

    pub fn new_provider_with_client(config: ProviderConfig, reqwest_client: Client) -> Box<dyn ChainTraits> {
        Self::build_provider(config, "", reqwest_client)
    }

    fn build_provider(config: ProviderConfig, user_agent: &str, reqwest_client: Client) -> Box<dyn ChainTraits> {
        let gem_client = ReqwestClient::new_with_user_agent(config.url.clone(), reqwest_client.clone(), user_agent.to_string());
        let chain = config.chain;

        match chain.chain_type() {
            ChainType::Bitcoin => ZcashProvider::new_or_else(BitcoinClient::new(gem_client, BitcoinChain::from_chain(chain).unwrap()), |client| Box::new(client)),
            ChainType::Ethereum => {
                let evm_chain = EVMChain::from_chain(chain).unwrap();
                let rpc_client = JsonRpcClient::new(gem_client.clone());
                let client = EthereumClient::new(rpc_client, evm_chain);
                TempoProvider::new_or_else(client, |client| {
                    let everstake = EverstakeClient::new(gem_client.clone().with_base_url(config.everstake_url.clone()));
                    let indexer = EVMIndexer::for_chain(
                        gem_client
                            .clone()
                            .with_base_url(alchemy_url(chain, &config.indexers.alchemy.url, AlchemyApi::JsonRpc))
                            .with_default_headers(HashMap::from([("Authorization".to_string(), format!("Bearer {}", config.indexers.alchemy.key))])),
                        gem_client.clone().with_base_url(format!("{}/{}", config.indexers.ankr.url, config.indexers.ankr.key)),
                        gem_client.clone().with_base_url(config.indexers.blockscout.url),
                        config.indexers.blockscout.key,
                        EtherscanClients::new(
                            gem_client.clone().with_base_url(config.indexers.etherscan.url),
                            Some(config.indexers.etherscan.key).filter(|key| !key.is_empty()),
                            gem_client.with_base_url(config.indexers.zksync.url),
                        ),
                        evm_chain,
                    );
                    if let Some(indexer) = indexer {
                        let indexer = Arc::new(indexer);
                        let transactions = Box::new(EVMTransactionsByAddressProvider::new(indexer.clone()));
                        let asset_balances = Box::new(EVMAssetBalanceProvider::new(indexer));
                        Box::new(match evm_chain {
                            EVMChain::Ethereum => EthereumProvider::new_with_provider(client.clone(), transactions, asset_balances, Box::new(EverstakeStakingClient::new(client, Some(everstake)))),
                            EVMChain::Monad => EthereumProvider::new_with_provider(client.clone(), transactions, asset_balances, Box::new(MonadStakingClient::new(client))),
                            EVMChain::SmartChain => EthereumProvider::new_with_provider(client.clone(), transactions, asset_balances, Box::new(BscStakingClient::new(client))),
                            _ => EthereumProvider::new(client, transactions, asset_balances),
                        })
                    } else {
                        Box::new(match evm_chain {
                            EVMChain::Ethereum => EthereumProvider::new_rpc_only_with_provider(client.clone(), Box::new(EverstakeStakingClient::new(client, Some(everstake)))),
                            EVMChain::Monad => EthereumProvider::new_rpc_only_with_provider(client.clone(), Box::new(MonadStakingClient::new(client))),
                            EVMChain::SmartChain => EthereumProvider::new_rpc_only_with_provider(client.clone(), Box::new(BscStakingClient::new(client))),
                            _ => EthereumProvider::new_rpc_only(client),
                        })
                    }
                })
            }
            ChainType::Cardano => Box::new(CardanoClient::new(gem_client)),
            ChainType::Cosmos => {
                let chain = CosmosChain::from_chain(chain).unwrap();
                Box::new(CosmosClient::new(chain, gem_client))
            }
            ChainType::Aptos => Box::new(AptosClient::new(gem_client.clone()).with_archive(gem_client.with_base_url(config.indexers.aptos.url))),
            ChainType::Sui => Box::new(SuiProvider::new(
                SuiClient::new_with_transport(config.url, Arc::new(ReqwestGrpcTransport::new_with_client(reqwest_client))),
                Box::new(SuiIndexer::new(gem_client.with_base_url(config.indexers.sui.url))),
            )),
            ChainType::Xrp => Box::new(XrpClient::new(JsonRpcClient::new(gem_client))),
            ChainType::Algorand => Box::new(AlgorandProvider::new(
                AlgorandClient::new(gem_client.clone()),
                Box::new(AlgorandIndexer::new(gem_client.with_base_url(config.indexers.algorand.url))),
            )),
            ChainType::Stellar => Box::new(StellarClient::new(gem_client)),
            ChainType::Near => Box::new(NearProvider::new(
                NearClient::new(JsonRpcClient::new(gem_client.clone())),
                Box::new(NearIndexer::new(
                    gem_client.clone().with_base_url(config.indexers.fastnear.transfers.url),
                    gem_client.with_base_url(config.indexers.fastnear.tx.url),
                )),
            )),
            ChainType::Polkadot => Box::new(PolkadotProvider::new(
                PolkadotClient::new(gem_client.clone()),
                Box::new(PolkadotIndexer::new(
                    gem_client
                        .with_base_url(config.indexers.subscan.url)
                        .with_default_headers(HashMap::from([("x-api-key".to_string(), config.indexers.subscan.key)])),
                )),
            )),
            ChainType::Solana => Box::new(SolanaProvider::new(SolanaClient::new(JsonRpcClient::new(gem_client)))),
            ChainType::Ton => Box::new(TonClient::new(gem_client)),
            ChainType::Tron => {
                let trongrid = TronGridClient::new(gem_client.clone().with_base_url(config.indexers.trongrid.url), config.indexers.trongrid.key);
                Box::new(TronProvider::new(TronClient::new(gem_client), Box::new(trongrid.clone()), Box::new(trongrid)))
            }
            ChainType::HyperCore => Box::new(HyperCoreClient::new(gem_client)),
            ChainType::Lightning => Box::new(LightningProvider::new(Arc::new(KeylessSessions))),
        }
    }

    pub fn get_chain_config(chain: Chain, settings: &Settings) -> &settings::Chain {
        match chain {
            Chain::Bitcoin => &settings.chains.bitcoin,
            Chain::BitcoinCash => &settings.chains.bitcoincash,
            Chain::Litecoin => &settings.chains.litecoin,
            Chain::Ethereum => &settings.chains.ethereum,
            Chain::SmartChain => &settings.chains.smartchain,
            Chain::Solana => &settings.chains.solana,
            Chain::Polygon => &settings.chains.polygon,
            Chain::Thorchain => &settings.chains.thorchain,
            Chain::Mayachain => &settings.chains.mayachain,
            Chain::Cosmos => &settings.chains.cosmos,
            Chain::Osmosis => &settings.chains.osmosis,
            Chain::Arbitrum => &settings.chains.arbitrum,
            Chain::Ton => &settings.chains.ton,
            Chain::Tron => &settings.chains.tron,
            Chain::Doge => &settings.chains.doge,
            Chain::Dash => &settings.chains.dash,
            Chain::Zcash => &settings.chains.zcash,
            Chain::Optimism => &settings.chains.optimism,
            Chain::Aptos => &settings.chains.aptos,
            Chain::Base => &settings.chains.base,
            Chain::AvalancheC => &settings.chains.avalanchec,
            Chain::Sui => &settings.chains.sui,
            Chain::Xrp => &settings.chains.xrp,
            Chain::OpBNB => &settings.chains.opbnb,
            Chain::Fantom => &settings.chains.fantom,
            Chain::Gnosis => &settings.chains.gnosis,
            Chain::Celestia => &settings.chains.celestia,
            Chain::Injective => &settings.chains.injective,
            Chain::Sei => &settings.chains.sei,
            Chain::SeiEvm => &settings.chains.seievm,
            Chain::Manta => &settings.chains.manta,
            Chain::Blast => &settings.chains.blast,
            Chain::Noble => &settings.chains.noble,
            Chain::ZkSync => &settings.chains.zksync,
            Chain::Linea => &settings.chains.linea,
            Chain::Mantle => &settings.chains.mantle,
            Chain::Celo => &settings.chains.celo,
            Chain::Near => &settings.chains.near,
            Chain::World => &settings.chains.world,
            Chain::Plasma => &settings.chains.plasma,
            Chain::Stellar => &settings.chains.stellar,
            Chain::Sonic => &settings.chains.sonic,
            Chain::Algorand => &settings.chains.algorand,
            Chain::Polkadot => &settings.chains.polkadot,
            Chain::Cardano => &settings.chains.cardano,
            Chain::Abstract => &settings.chains.abstract_chain,
            Chain::Berachain => &settings.chains.berachain,
            Chain::Ink => &settings.chains.ink,
            Chain::Unichain => &settings.chains.unichain,
            Chain::Hyperliquid => &settings.chains.hyperliquid,
            Chain::HyperCore => &settings.chains.hypercore,
            Chain::Monad => &settings.chains.monad,
            Chain::XLayer => &settings.chains.xlayer,
            Chain::Robinhood => &settings.chains.robinhood,
            Chain::Stable => &settings.chains.stable,
            Chain::Tempo => &settings.chains.tempo,
            Chain::Arc => &settings.chains.arc,
            Chain::Lightning => &settings.chains.lightning,
        }
    }

    pub fn get_chain_endpoints(settings: &Settings) -> HashMap<Chain, String> {
        Chain::all().into_iter().map(|chain| (chain, Self::get_chain_url(chain, settings))).filter(|(_, url)| !url.is_empty()).collect()
    }

    pub fn get_chain_url(chain: Chain, settings: &Settings) -> String {
        if settings.dynode.url.is_empty() {
            Self::get_chain_config(chain, settings).url.clone()
        } else {
            format!("{}/{}", settings.dynode.url, chain.as_ref())
        }
    }
}

#[cfg(test)]
mod tests {
    use futures::executor::block_on;
    use reqwest::Error;

    use super::*;

    #[test]
    fn test_sui_preserves_client_configuration() {
        let client = Client::builder().https_only(true).build().unwrap();
        let provider = ProviderFactory::new_provider_with_client(ProviderConfig::new(Chain::Sui, "http://example.com"), client);
        let error = block_on(provider.get_chain_id()).unwrap_err();

        assert!(error.downcast_ref::<Error>().unwrap().is_builder());
    }
}
