use gem_client::{Target, build_path_with_query};

use super::models::{QuoteQuery, QuoteSellQuery};

#[derive(Clone, Debug)]
pub enum MercuryoTarget {
    BuyRate { query: QuoteQuery },
    Convert { query: QuoteSellQuery },
    Currencies,
    CardCountries,
    BuyLimits { from: String, to: String, widget_id: String },
    SellLimits,
}

impl Target for MercuryoTarget {
    fn path(&self) -> String {
        match self {
            Self::BuyRate { query } => build_path_with_query("/v1.6/widget/buy/rate", query),
            Self::Convert { query } => build_path_with_query("/v1.6/public/convert", query),
            Self::Currencies => "/v1.6/lib/currencies".to_string(),
            Self::CardCountries => "/v1.6/public/card-countries?type=alpha2".to_string(),
            Self::BuyLimits { from, to, widget_id } => build_path_with_query("/v1.6/public/currency-limits", &[("from", from.as_str()), ("to", to.as_str()), ("widget_id", widget_id.as_str()), ("type", "buy")]),
            Self::SellLimits => "/v1.6/lib/limits/sell".to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_path() {
        let target = MercuryoTarget::BuyLimits {
            from: "BTC".to_string(),
            to: "USD".to_string(),
            widget_id: "widget".to_string(),
        };

        assert_eq!(target.path(), "/v1.6/public/currency-limits?from=BTC&to=USD&widget_id=widget&type=buy");
    }
}
