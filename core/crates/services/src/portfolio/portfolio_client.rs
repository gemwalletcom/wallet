use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::error::Error;
use std::sync::Arc;

use cacher::{CacherClient, ThrottledTask};
use config_keys::ConfigKey;
use num_bigint::{BigInt, BigUint};
use number_formatter::BigNumberFormatter;
use primitives::{AssetBalanceChange, AssetId, BalanceHistorySource, ChainAddress, ChartPeriod, ChartValue, ChartValuePercentage, DateTime, PortfolioAllocation, PortfolioAsset, PortfolioAssets, PriceChangeCalculator, RequestError};
use streamer::StreamProducerQueue;

use super::repository::{PortfolioPrice, Repository};
use crate::ConfigCacher;

pub struct PortfolioClient {
    repository: Arc<dyn Repository>,
    config: Arc<ConfigCacher>,
    throttle: CacherClient,
    stream_producer: Arc<dyn StreamProducerQueue>,
    assets_limit: usize,
}

struct AssetValues {
    asset_id: AssetId,
    current_value: f64,
    values: Vec<AssetValue>,
}

struct AssetValue {
    date: DateTime,
    value: f64,
    gain: f64,
}

impl PortfolioClient {
    pub(crate) fn new(repository: Arc<dyn Repository>, config: Arc<ConfigCacher>, throttle: CacherClient, stream_producer: Arc<dyn StreamProducerQueue>, assets_limit: usize) -> Self {
        Self {
            repository,
            config,
            throttle,
            stream_producer,
            assets_limit,
        }
    }

    pub async fn get_wallet_portfolio(&self, device_id: i32, wallet_id: i32, assets: Vec<PortfolioAsset>, period: ChartPeriod) -> Result<PortfolioAssets, Box<dyn Error + Send + Sync>> {
        let addresses = self.repository.get_addresses(device_id, wallet_id).await?;
        let assets = assets.into_iter().filter(|asset| asset.asset_id.chain.balance_history_source().is_some()).collect::<Vec<_>>();
        let endpoint_addresses = source_addresses(&addresses, BalanceHistorySource::Endpoint);
        let endpoint_changes = self.repository.get_balance_changes(endpoint_addresses.iter().map(|address| address.address.clone()).collect()).await?;
        self.publish_fetch_balance_changes(addresses_to_read(endpoint_addresses, &assets, &endpoint_changes)).await?;
        let transaction_changes = self.transaction_changes(source_addresses(&addresses, BalanceHistorySource::Transactions)).await?;
        self.get_portfolio(assets, [endpoint_changes, transaction_changes].concat(), period).await
    }

    async fn publish_fetch_balance_changes(&self, addresses: Vec<ChainAddress>) -> Result<(), Box<dyn Error + Send + Sync>> {
        let mut unread = Vec::new();
        for address in addresses {
            let task = ThrottledTask::FetchBalanceChanges {
                chain: address.chain.as_ref(),
                address: &address.address,
            };
            if self.throttle.try_start(task).await? {
                unread.push(address);
            }
        }
        self.stream_producer.publish_fetch_balance_changes(unread).await?;
        Ok(())
    }

    async fn transaction_changes(&self, addresses: Vec<ChainAddress>) -> Result<Vec<AssetBalanceChange>, Box<dyn Error + Send + Sync>> {
        let mut changes = Vec::new();
        for address in addresses.into_iter().map(|address| address.address).collect::<HashSet<_>>() {
            let transactions = self.repository.get_transactions(address.clone()).await?;
            changes.extend(transactions.iter().flat_map(|transaction| transaction.balance_changes(&address)));
        }
        changes.retain(|change| change.asset_id.chain.balance_history_source() != Some(BalanceHistorySource::Endpoint));
        changes.sort_by_key(|change| change.created_at);
        Ok(changes)
    }

    pub async fn get_portfolio_assets(&self, assets: Vec<PortfolioAsset>, period: ChartPeriod) -> Result<PortfolioAssets, Box<dyn Error + Send + Sync>> {
        let held_since_the_start = assets
            .iter()
            .map(|asset| AssetBalanceChange {
                asset_id: asset.asset_id.clone(),
                value: asset.value.clone().into(),
                created_at: DateTime::from_timestamp(0),
            })
            .collect();
        self.get_portfolio(assets, held_since_the_start, period).await
    }

    async fn get_portfolio(&self, assets: Vec<PortfolioAsset>, changes: Vec<AssetBalanceChange>, period: ChartPeriod) -> Result<PortfolioAssets, Box<dyn Error + Send + Sync>> {
        if assets.len() > self.assets_limit {
            return Err(RequestError::LimitReached.into());
        }
        let primary_price_max_age = self.config.get_duration(ConfigKey::PricePrimaryMaxAge).await?;
        let asset_ids = assets.iter().map(|asset| asset.asset_id.clone()).collect();
        let prices = self.repository.get_portfolio_prices(asset_ids, period, primary_price_max_age).await?;
        let mut asset_changes = HashMap::<_, Vec<_>>::new();
        for change in changes {
            asset_changes.entry(change.asset_id.clone()).or_default().push(change);
        }
        let assets = assets
            .into_iter()
            .zip(prices)
            .filter_map(|(asset, price)| {
                let changes = asset_changes.remove(&asset.asset_id).unwrap_or_default();
                asset_values(asset, price?, changes)
            })
            .collect();
        Ok(portfolio_assets(assets))
    }
}

pub(crate) fn source_addresses(addresses: &[ChainAddress], source: BalanceHistorySource) -> Vec<ChainAddress> {
    addresses.iter().filter(|address| address.chain.balance_history_source() == Some(source)).cloned().collect()
}

fn addresses_to_read(addresses: Vec<ChainAddress>, assets: &[PortfolioAsset], changes: &[AssetBalanceChange]) -> Vec<ChainAddress> {
    let recorded = AssetBalanceChange::totals(changes);
    let chains = assets
        .iter()
        .filter(|asset| asset.value == BigUint::ZERO || recorded.get(&asset.asset_id) != Some(&asset.value.clone().into()))
        .map(|asset| asset.asset_id.chain)
        .collect::<HashSet<_>>();
    addresses.into_iter().filter(|address| chains.contains(&address.chain)).collect()
}

fn asset_values(asset: PortfolioAsset, price: PortfolioPrice, changes: Vec<AssetBalanceChange>) -> Option<AssetValues> {
    let amount = |balance: &BigUint| BigNumberFormatter::value_as_f64(balance, price.asset.decimals).ok();
    let current_value = amount(&asset.value)? * price.price;
    let mut balance = asset.value;
    let mut recorded = changes.iter().map(|change| &change.value).sum::<BigInt>();
    let mut changes = changes.into_iter().rev().peekable();
    let mut next_date = None;
    let mut next_price = price.price;
    let mut values = Vec::with_capacity(price.charts.len());
    let mut charts = price.charts;
    if let Some((_, latest_price)) = charts.last_mut() {
        *latest_price = price.price;
    }
    for (date, chart_price) in charts.into_iter().rev() {
        if let Some(next_date) = next_date {
            while let Some(change) = changes.next_if(|change| change.created_at >= next_date) {
                recorded -= change.value;
            }
            balance = recorded.to_biguint().unwrap_or_default();
        }
        let amount = amount(&balance)?;
        values.push(AssetValue {
            date,
            value: amount * chart_price,
            gain: amount * (next_price - chart_price),
        });
        next_date = Some(date);
        next_price = chart_price;
    }
    Some(AssetValues {
        asset_id: asset.asset_id,
        current_value,
        values,
    })
}

fn portfolio_assets(assets: Vec<AssetValues>) -> PortfolioAssets {
    let mut totals = BTreeMap::<DateTime, (f64, f64)>::new();
    for asset in assets.iter().flat_map(|asset| &asset.values) {
        let (value, gain) = totals.entry(asset.date).or_default();
        *value += asset.value;
        *gain += asset.gain;
    }
    let mut total_pnl = 0.0;
    let (values, pnl_values): (Vec<ChartValue>, Vec<ChartValue>) = totals
        .into_iter()
        .skip_while(|(_, (value, _))| *value == 0.0)
        .map(|(date, (value, gain))| {
            let timestamp = date.timestamp() as i32;
            let pnl = total_pnl;
            total_pnl += gain;
            (ChartValue { timestamp, value }, ChartValue { timestamp, value: pnl })
        })
        .unzip();

    let total_value: f64 = assets.iter().map(|asset| asset.current_value).sum();
    let cmp = |a: &&ChartValue, b: &&ChartValue| a.value.partial_cmp(&b.value).unwrap_or(Ordering::Equal);
    let percentage = |value: &ChartValue| ChartValuePercentage {
        date: DateTime::from_timestamp(value.timestamp as i64),
        value: value.value,
        percentage: PriceChangeCalculator::percentage(value.value, total_value),
    };

    PortfolioAssets {
        total_value,
        all_time_high: values.iter().max_by(cmp).map(percentage),
        all_time_low: values.iter().min_by(cmp).map(percentage),
        values,
        total_pnl,
        pnl_values,
        allocation: assets
            .into_iter()
            .filter(|asset| asset.current_value > 0.0)
            .map(|asset| PortfolioAllocation {
                asset_id: asset.asset_id,
                value: asset.current_value,
                percentage: asset.current_value / total_value,
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use primitives::{Asset, Chain, Transaction, TransactionState};

    use super::*;
    use crate::testkit::{MemoryConfigRepository, MemoryPortfolioRepository, RecordingStreamProducer};

    impl PortfolioClient {
        fn mock(repository: MemoryPortfolioRepository) -> Self {
            Self::new(
                Arc::new(repository),
                Arc::new(ConfigCacher::new(Arc::new(MemoryConfigRepository::new()))),
                CacherClient::mock(),
                Arc::new(RecordingStreamProducer::new()),
                2,
            )
        }
    }

    #[tokio::test]
    async fn test_portfolio_refuses_more_assets_than_the_limit() {
        let asset = |chain| PortfolioAsset {
            asset_id: AssetId::from_chain(chain),
            value: BigUint::from(1u64),
        };
        let client = PortfolioClient::mock(MemoryPortfolioRepository::default().with_prices(vec![None, None]));

        assert!(client.get_portfolio_assets(vec![asset(Chain::Bitcoin), asset(Chain::Ethereum)], ChartPeriod::Day).await.is_ok());
        let error = client
            .get_portfolio_assets(vec![asset(Chain::Bitcoin), asset(Chain::Ethereum), asset(Chain::Solana)], ChartPeriod::Day)
            .await
            .unwrap_err();
        assert_eq!(error.downcast_ref::<RequestError>(), Some(&RequestError::LimitReached));
    }

    #[tokio::test]
    async fn test_portfolio_skips_unpriced_assets() {
        let at = DateTime::from_timestamp(1_700_000_000);
        let bitcoin = PortfolioPrice {
            asset: Asset::mock_btc(),
            price: 100.0,
            charts: vec![(at, 90.0)],
        };
        let client = PortfolioClient::mock(MemoryPortfolioRepository::default().with_prices(vec![Some(bitcoin), None]));
        let assets = vec![
            PortfolioAsset {
                asset_id: AssetId::from_chain(Chain::Bitcoin),
                value: BigUint::from(200_000_000u64),
            },
            PortfolioAsset {
                asset_id: AssetId::from_chain(Chain::Ethereum),
                value: BigUint::from(1u64),
            },
        ];

        let portfolio = client.get_portfolio_assets(assets, ChartPeriod::Day).await.unwrap();

        assert_eq!(portfolio.total_value, 200.0);
        assert_eq!(portfolio.values, vec![ChartValue { timestamp: 1_700_000_000, value: 200.0 }]);
        assert_eq!(portfolio.allocation.len(), 1);
        assert_eq!(portfolio.allocation[0].asset_id, AssetId::from_chain(Chain::Bitcoin));
        assert_eq!(portfolio.allocation[0].percentage, 1.0);
    }

    #[tokio::test]
    async fn test_portfolio_all_time_percentages_measure_the_current_value_from_the_extreme() {
        let bitcoin = PortfolioPrice {
            asset: Asset::mock_btc(),
            price: 100.0,
            charts: vec![
                (DateTime::from_timestamp(1_700_000_000), 120.0),
                (DateTime::from_timestamp(1_700_003_600), 80.0),
                (DateTime::from_timestamp(1_700_007_200), 90.0),
            ],
        };
        let client = PortfolioClient::mock(MemoryPortfolioRepository::default().with_prices(vec![Some(bitcoin)]));
        let assets = vec![PortfolioAsset {
            asset_id: AssetId::from_chain(Chain::Bitcoin),
            value: BigUint::from(100_000_000u64),
        }];

        let portfolio = client.get_portfolio_assets(assets, ChartPeriod::Day).await.unwrap();

        assert_eq!(
            portfolio.all_time_high.unwrap().percentage,
            -16.666666666666664,
            "a $100 portfolio below its $120 high is down, as an asset's all-time high reads"
        );
        assert_eq!(portfolio.all_time_low.unwrap().percentage, 25.0);
    }

    #[test]
    fn test_addresses_to_read_skip_a_balance_that_did_not_move() {
        let bitcoin = Chain::Bitcoin.as_asset_id();
        let addresses = vec![ChainAddress::new(Chain::Bitcoin, "bitcoin".to_string()), ChainAddress::new(Chain::Litecoin, "litecoin".to_string())];
        let changes = vec![AssetBalanceChange::mock(bitcoin.clone(), 100, 1_700_000_000), AssetBalanceChange::mock(bitcoin.clone(), -60, 1_700_086_400)];
        let read = |value: u32, changes: &[AssetBalanceChange]| {
            let assets = [PortfolioAsset {
                asset_id: bitcoin.clone(),
                value: BigUint::from(value),
            }];
            addresses_to_read(addresses.clone(), &assets, changes).into_iter().map(|address| address.chain).collect::<Vec<_>>()
        };

        assert_eq!(read(40, &changes), vec![], "the recorded changes add up to the balance");
        assert_eq!(read(50, &changes), vec![Chain::Bitcoin], "the balance moved since the last read");
        assert_eq!(read(40, &[]), vec![Chain::Bitcoin], "nothing is recorded yet");
        assert_eq!(read(0, &[]), vec![Chain::Bitcoin], "an empty address may have held funds before");
        assert_eq!(
            read(0, &[changes[0].clone(), AssetBalanceChange::mock(bitcoin.clone(), -100, 1_700_086_400)]),
            vec![Chain::Bitcoin],
            "funds may have come and gone since the last read"
        );
        assert_eq!(addresses_to_read(addresses.clone(), &[], &changes), vec![], "a coin the chart leaves out is not read");
    }

    #[tokio::test]
    async fn test_transaction_changes_are_in_order_and_leave_out_coins_with_their_own_history() {
        let swap = |timestamp: i64| Transaction {
            state: TransactionState::Confirmed,
            created_at: DateTime::from_timestamp(timestamp),
            ..Transaction::mock_swap()
        };
        let (first, second) = (swap(1_700_000_000), swap(1_700_086_400));
        let client = PortfolioClient::mock(MemoryPortfolioRepository::default().with_transactions(vec![second.clone(), first.clone()]));
        let addresses = [Chain::Ethereum, Chain::SmartChain].map(|chain| ChainAddress::new(chain, first.from.clone())).to_vec();

        let changes = client.transaction_changes(addresses).await.unwrap();

        assert_eq!(
            changes.iter().map(|change| change.created_at).collect::<Vec<_>>(),
            vec![first.created_at, second.created_at],
            "an address shared by networks counts once"
        );
        assert!(changes.iter().all(|change| change.asset_id == Chain::Ethereum.as_asset_id()), "bitcoin received in a swap is in its own history");
    }

    #[test]
    fn test_asset_values_use_the_balance_of_each_point() {
        let price = |charts: [(i64, f64); 4]| PortfolioPrice {
            asset: Asset::mock_btc(),
            price: 100.0,
            charts: charts.into_iter().map(|(timestamp, price)| (DateTime::from_timestamp(timestamp), price)).collect(),
        };
        let values = |value: u64, changes: Vec<(i64, i64)>| {
            let asset_id = Chain::Bitcoin.as_asset_id();
            let changes = changes.into_iter().map(|(value, timestamp)| AssetBalanceChange::mock(asset_id.clone(), value, timestamp)).collect();
            let asset = PortfolioAsset { asset_id, value: BigUint::from(value) };
            let values = asset_values(asset, price([(100, 10.0), (200, 20.0), (300, 30.0), (400, 40.0)]), changes).unwrap();
            (values.current_value, values.values.into_iter().rev().map(|value| value.value).collect::<Vec<_>>())
        };

        assert_eq!(values(200_000_000, vec![]), (200.0, vec![0.0, 0.0, 0.0, 200.0]), "without recorded changes only the balance now is known");
        assert_eq!(
            values(300_000_000, vec![(100_000_000, 50)]),
            (300.0, vec![10.0, 20.0, 30.0, 300.0]),
            "a deposit not recorded yet counts from now, not from the start"
        );
        assert_eq!(
            values(200_000_000, vec![(300_000_000, 250), (-100_000_000, 350)]),
            (200.0, vec![0.0, 60.0, 60.0, 200.0]),
            "a point holds the balance at its end"
        );
        assert_eq!(values(0, vec![(300_000_000, 150), (-300_000_000, 400)]), (0.0, vec![30.0, 60.0, 90.0, 0.0]), "a sold asset keeps its past");
        assert_eq!(
            values(100_000_000, vec![(-200_000_000, 250), (500_000_000, 350)]),
            (100.0, vec![0.0, 0.0, 90.0, 100.0]),
            "a missing change never makes a balance negative"
        );
    }

    #[tokio::test]
    async fn test_portfolio_starts_at_the_first_balance() {
        let bitcoin = PortfolioPrice {
            asset: Asset::mock_btc(),
            price: 100.0,
            charts: vec![(DateTime::from_timestamp(100), 50.0), (DateTime::from_timestamp(200), 80.0), (DateTime::from_timestamp(300), 90.0)],
        };
        let client = PortfolioClient::mock(MemoryPortfolioRepository::default().with_prices(vec![Some(bitcoin)]));
        let asset_id = Chain::Bitcoin.as_asset_id();
        let changes = vec![AssetBalanceChange::mock(asset_id.clone(), 100_000_000, 250)];
        let assets = vec![PortfolioAsset {
            asset_id,
            value: BigUint::from(100_000_000u64),
        }];

        let portfolio = client.get_portfolio(assets, changes, ChartPeriod::All).await.unwrap();

        assert_eq!(portfolio.values, vec![ChartValue { timestamp: 200, value: 80.0 }, ChartValue { timestamp: 300, value: 100.0 }]);
        assert_eq!(portfolio.all_time_low.unwrap().value, 80.0);
        assert_eq!(portfolio.pnl_values, vec![ChartValue { timestamp: 200, value: 0.0 }, ChartValue { timestamp: 300, value: 20.0 }]);
        assert_eq!(portfolio.total_pnl, 20.0);
    }

    #[tokio::test]
    async fn test_portfolio_pnl_counts_price_moves_and_not_funds_that_move() {
        let price = |asset: Asset, price: f64, charts: [f64; 4]| {
            Some(PortfolioPrice {
                asset,
                price,
                charts: [100, 200, 300, 400].into_iter().zip(charts).map(|(timestamp, price)| (DateTime::from_timestamp(timestamp), price)).collect(),
            })
        };
        let pnl = async |balances: [u64; 2], changes: Vec<AssetBalanceChange>| {
            let prices = vec![price(Asset::mock_btc(), 50.0, [10.0, 20.0, 30.0, 40.0]), price(Asset::mock_ethereum_usdc(), 1.0, [1.0; 4])];
            let client = PortfolioClient::mock(MemoryPortfolioRepository::default().with_prices(prices));
            let assets = [Asset::mock_btc(), Asset::mock_ethereum_usdc()]
                .into_iter()
                .zip(balances)
                .map(|(asset, value)| PortfolioAsset { asset_id: asset.id, value: value.into() })
                .collect();
            let portfolio = client.get_portfolio(assets, changes, ChartPeriod::All).await.unwrap();
            (portfolio.total_pnl, portfolio.pnl_values.into_iter().map(|value| value.value).collect::<Vec<_>>())
        };
        let bitcoin = |value: i64, timestamp: i64| AssetBalanceChange::mock(Asset::mock_btc().id, value, timestamp);
        let usdc = |value: i64, timestamp: i64| AssetBalanceChange::mock(Asset::mock_ethereum_usdc().id, value, timestamp);

        assert_eq!(pnl([100_000_000, 0], vec![bitcoin(100_000_000, 50)]).await, (40.0, vec![0.0, 10.0, 20.0, 40.0]), "a held asset gains what its price gained");
        assert_eq!(
            pnl([200_000_000, 0], vec![bitcoin(100_000_000, 50), bitcoin(100_000_000, 250)]).await,
            (70.0, vec![0.0, 10.0, 30.0, 70.0]),
            "a deposit is not a gain, only what it earns after"
        );
        assert_eq!(
            pnl([0, 0], vec![bitcoin(100_000_000, 50), bitcoin(-100_000_000, 250)]).await,
            (10.0, vec![0.0, 10.0, 10.0, 10.0]),
            "a withdrawal is not a loss and keeps what was earned"
        );
        assert_eq!(
            pnl([0, 30_000_000], vec![bitcoin(100_000_000, 50), bitcoin(-100_000_000, 250), usdc(30_000_000, 250)]).await,
            (10.0, vec![0.0, 10.0, 10.0, 10.0]),
            "a swap to a stablecoin keeps the gain"
        );
        assert_eq!(pnl([0, 30_000_000], vec![usdc(30_000_000, 50)]).await, (0.0, vec![0.0; 4]), "a stablecoin earns nothing");
    }
}
