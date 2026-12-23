use gem_client::{Target, build_path_with_query};
use primitives::{ChartPeriod, Currency};

use crate::mapper::map_history_interval;
use crate::model::USD_ID;

const FEAR_AND_GREED_HISTORY_DAYS: usize = 365;

#[derive(Clone, Debug)]
pub enum CoinMarketCapTarget {
    LatestListings { limit: usize },
    TrendingListings { limit: usize },
    Info { key: String, value: String },
    FiatRate { currency: Currency },
    GlobalMetrics,
    GlobalMetricsHistory { period: ChartPeriod },
    FearAndGreed,
    FearAndGreedHistory,
}

impl Target for CoinMarketCapTarget {
    fn path(&self) -> String {
        match self {
            Self::LatestListings { limit } => format!("/v1/cryptocurrency/listings/latest?limit={limit}"),
            Self::TrendingListings { limit } => format!("/v1/cryptocurrency/trending/latest?limit={limit}"),
            Self::Info { key, value } => build_path_with_query("/v2/cryptocurrency/info", &[(key, value)]),
            Self::FiatRate { currency } => build_path_with_query("/v2/tools/price-conversion", &[("amount", "1".to_string()), ("id", USD_ID.to_string()), ("convert", currency.as_ref().to_string())]),
            Self::GlobalMetrics => "/v1/global-metrics/quotes/latest".to_string(),
            Self::GlobalMetricsHistory { period } => {
                let (interval, count) = map_history_interval(*period);
                format!("/v1/global-metrics/quotes/historical?interval={interval}&count={count}&aux=total_volume_24h")
            }
            Self::FearAndGreed => "/v3/fear-and-greed/latest".to_string(),
            Self::FearAndGreedHistory => format!("/v3/fear-and-greed/historical?limit={FEAR_AND_GREED_HISTORY_DAYS}"),
        }
    }
}
