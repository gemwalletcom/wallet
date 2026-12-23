use std::collections::HashMap;
use std::error::Error;
use std::sync::Arc;
use std::time::Duration;

use primitives::{AssetId, DAY, DateTime, DurationExt, HOUR};

use crate::assets::repository::Repository;

#[derive(Clone, Copy)]
pub struct UsageRankUpdaterConfig {
    pub batch_size: usize,
    pub retention: Duration,
}

pub struct UsageRankUpdater {
    repository: Arc<dyn Repository>,
    config: UsageRankUpdaterConfig,
}

impl UsageRankUpdater {
    pub(crate) fn new(repository: Arc<dyn Repository>, config: UsageRankUpdaterConfig) -> Self {
        UsageRankUpdater { repository, config }
    }

    pub async fn update_usage_ranks(&self) -> Result<usize, Box<dyn Error + Send + Sync>> {
        let now = DateTime::now();
        let retain_since = now - self.config.retention;
        Ok(self.repository.update_usage_ranks(usage_windows(now, retain_since), retain_since, self.config.batch_size).await?)
    }
}

fn usage_windows(now: DateTime, retain_since: DateTime) -> Vec<(DateTime, i64)> {
    vec![(now - HOUR, 250), (now - DAY, 100), (now - Duration::days(7), 10), (retain_since, 1)]
}

pub(crate) fn usage_ranks(weighted_counts: Vec<(Vec<(AssetId, i64)>, i64)>) -> Vec<(AssetId, i32)> {
    let mut raw_scores: HashMap<AssetId, i64> = HashMap::new();
    for (counts, weight) in weighted_counts {
        for (asset_id, count) in counts {
            *raw_scores.entry(asset_id).or_insert(0) += count * weight;
        }
    }
    usage_ranks_from_scores(raw_scores)
}

#[cfg(test)]
fn calculate_usage_ranks(counts_1h: &[(AssetId, i64)], counts_24h: &[(AssetId, i64)], counts_7d: &[(AssetId, i64)], counts_30d: &[(AssetId, i64)]) -> Vec<(AssetId, i32)> {
    let counts = [counts_1h, counts_24h, counts_7d, counts_30d].map(<[(AssetId, i64)]>::to_vec);
    let now = DateTime::now();
    usage_ranks(counts.into_iter().zip(usage_windows(now, now - Duration::days(30))).map(|(counts, (_, weight))| (counts, weight)).collect())
}

fn usage_ranks_from_scores(raw_scores: HashMap<AssetId, i64>) -> Vec<(AssetId, i32)> {
    if raw_scores.is_empty() {
        return vec![];
    }

    let mut scores: Vec<(AssetId, i64)> = raw_scores.into_iter().collect();
    scores.sort_by_key(|a| a.1);

    let total = scores.len() as f64;
    scores
        .into_iter()
        .enumerate()
        .map(|(position, (asset_id, _))| {
            let percentile = ((position as f64 + 1.0) / total * 100.0).round() as i32;
            (asset_id, percentile.min(100))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use primitives::Chain;

    #[test]
    fn test_calculate_usage_ranks_empty() {
        let result = calculate_usage_ranks(&[], &[], &[], &[]);
        assert!(result.is_empty());
    }

    #[test]
    fn test_calculate_usage_ranks_single() {
        let counts_1h = vec![(Chain::Bitcoin.as_asset_id(), 10)];
        let result = calculate_usage_ranks(&counts_1h, &[], &[], &[]);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].0, Chain::Bitcoin.as_asset_id());
        assert_eq!(result[0].1, 100);
    }

    #[test]
    fn test_calculate_usage_ranks_multiple() {
        let counts_1h = vec![(Chain::Bitcoin.as_asset_id(), 100), (Chain::Ethereum.as_asset_id(), 10), (Chain::Solana.as_asset_id(), 1)];
        let result = calculate_usage_ranks(&counts_1h, &[], &[], &[]);
        assert_eq!(result.len(), 3);

        let asset1_rank = result.iter().find(|(id, _)| *id == Chain::Bitcoin.as_asset_id()).map(|(_, r)| *r).unwrap();
        let asset2_rank = result.iter().find(|(id, _)| *id == Chain::Ethereum.as_asset_id()).map(|(_, r)| *r).unwrap();
        let asset3_rank = result.iter().find(|(id, _)| *id == Chain::Solana.as_asset_id()).map(|(_, r)| *r).unwrap();

        assert_eq!(asset3_rank, 33);
        assert_eq!(asset2_rank, 67);
        assert_eq!(asset1_rank, 100);
    }

    #[test]
    fn test_calculate_usage_ranks_weighted() {
        let bitcoin = Chain::Bitcoin.as_asset_id();
        let solana = Chain::Solana.as_asset_id();
        let ethereum = Chain::Ethereum.as_asset_id();
        let counts_1h = vec![(bitcoin.clone(), 4)];
        let counts_24h = vec![(bitcoin.clone(), 4), (solana.clone(), 10)];
        let counts_7d = vec![(bitcoin.clone(), 4), (solana.clone(), 20)];
        let counts_30d = vec![(bitcoin.clone(), 4), (solana.clone(), 20), (ethereum.clone(), 1000)];

        let result = calculate_usage_ranks(&counts_1h, &counts_24h, &counts_7d, &counts_30d);

        assert_eq!(result, vec![(ethereum, 33), (solana, 67), (bitcoin, 100)]);
    }
}
