use std::fmt;
use std::str::FromStr;

pub(crate) use primitives::MAX_QUERY_LIMIT;
use primitives::currency::Currency;
use primitives::{AssetId, Chain, ChartPeriod, DateTime, FiatProviderName, FiatQuoteType, MarketMetric, NFTAssetId, NFTCollectionId, PlatformStore, SwapProvider, TransactionId, WalletId};
use serde::de::{self, Deserialize, Deserializer};

const MAX_IDENTIFIER_LENGTH: usize = 256;
const MAX_SEARCH_QUERY_LENGTH: usize = 128;

macro_rules! string_param {
    ($name:ident, $inner:ty, $label:literal, $parse:expr) => {
        pub struct $name(pub $inner);

        impl FromStr for $name {
            type Err = String;

            fn from_str(value: &str) -> Result<Self, Self::Err> {
                let parse: fn(&str) -> Option<$inner> = $parse;
                parse(value).map(Self).ok_or_else(|| concat!("Invalid ", $label).to_string())
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let value = String::deserialize(deserializer)?;
                value.parse().map_err(de::Error::custom)
            }
        }

        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}({:?})", stringify!($name), self.0)
            }
        }
    };
}

pub fn lenient<'de, D: Deserializer<'de>, T: FromStr>(deserializer: D) -> Result<Option<T>, D::Error> {
    Ok(Option::<String>::deserialize(deserializer)?.and_then(|value| value.parse().ok()))
}

pub fn timestamp<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<DateTime>, D::Error> {
    Ok(lenient(deserializer)?.map(DateTime::from_timestamp))
}

fn identifier(value: &str) -> Option<&str> {
    let has_id_characters = value.chars().all(|char| char.is_ascii_alphanumeric() || "_-:.+/=".contains(char));
    (has_id_characters && !value.contains("..") && (1..=MAX_IDENTIFIER_LENGTH).contains(&value.len())).then_some(value)
}

string_param!(ChainParam, Chain, "chain", |value| Chain::from_str(value).ok());
string_param!(TransactionIdParam, TransactionId, "transaction id", |value| identifier(value).and_then(|value| value.parse().ok()));
string_param!(TransactionHashParam, String, "transaction hash", |value| identifier(value).map(str::to_string));
string_param!(TokenIdParam, String, "token id", |value| identifier(value).map(str::to_string));
string_param!(DeviceIdParam, String, "device id", |value| identifier(value).map(str::to_string));
string_param!(WalletIdParam, WalletId, "wallet id", |value| identifier(value).and_then(WalletId::from_id));
string_param!(FiatQuoteTypeParam, FiatQuoteType, "quote type", |value| FiatQuoteType::from_str(value).ok());
string_param!(AddressParam, String, "address", |value| identifier(value).map(str::to_string));
string_param!(NftCollectionIdParam, NFTCollectionId, "collection id", |value| identifier(value).and_then(|value| value.parse().ok()));
string_param!(NftAssetIdParam, NFTAssetId, "nft asset id", |value| identifier(value).and_then(|value| value.parse().ok()));
string_param!(AssetIdParam, AssetId, "asset_id", |value| identifier(value).and_then(AssetId::new));
string_param!(FiatQuoteIdParam, String, "quote id", |value| identifier(value).map(str::to_string));
string_param!(RedemptionCodeParam, String, "redemption code", |value| identifier(value).map(str::to_string));
string_param!(ChartPeriodParam, ChartPeriod, "period", |value| ChartPeriod::from_str(value).ok());
string_param!(MarketMetricParam, MarketMetric, "metric", |value| MarketMetric::from_str(value).ok());
string_param!(SwapProviderParam, SwapProvider, "provider", |value| SwapProvider::from_str(value).ok());
string_param!(FiatProviderIdParam, FiatProviderName, "provider", |value| FiatProviderName::from_str(value).ok());
string_param!(SearchQueryParam, String, "query length", |value| (value.len() <= MAX_SEARCH_QUERY_LENGTH).then(|| value.to_string()));
string_param!(CurrencyParam, Currency, "currency", |value| Currency::from_str(value).ok());
string_param!(PlatformStoreParam, PlatformStore, "platform store", |value| PlatformStore::from_str(value).ok());

impl Default for CurrencyParam {
    fn default() -> Self {
        Self(Currency::USD)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct QueryLimitParam(pub usize);

impl Default for QueryLimitParam {
    fn default() -> Self {
        Self(MAX_QUERY_LIMIT)
    }
}

impl<'de> Deserialize<'de> for QueryLimitParam {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = String::deserialize(deserializer)?;
        let limit = usize::from_str(&value).map_err(|_| de::Error::custom(format!("Invalid limit: {value}")))?;
        Ok(Self(limit.min(MAX_QUERY_LIMIT)))
    }
}

#[cfg(test)]
mod tests {
    use axum::extract::Query;
    use axum::extract::rejection::QueryRejection;
    use http::Uri;
    use serde::Deserialize;

    use super::*;

    #[derive(Deserialize)]
    struct Params {
        #[serde(default)]
        currency: CurrencyParam,
        #[serde(default)]
        limit: QueryLimitParam,
    }

    fn parse(query: &str) -> Result<Params, QueryRejection> {
        Query::try_from_uri(&format!("/?{query}").parse::<Uri>().unwrap()).map(|query| query.0)
    }

    #[test]
    fn test_query_params_default_and_validate() {
        let params = parse("").unwrap();
        assert_eq!(params.currency.0, Currency::USD);
        assert_eq!(params.limit.0, MAX_QUERY_LIMIT);

        let params = parse("currency=EUR&limit=50").unwrap();
        assert_eq!(params.currency.0, Currency::EUR);
        assert_eq!(params.limit.0, 50);

        assert_eq!(parse("limit=200").unwrap().limit.0, MAX_QUERY_LIMIT);
        assert!(parse("currency=BAD").is_err());
        assert!(parse("limit=invalid").is_err());
        assert_eq!("a".repeat(129).parse::<SearchQueryParam>().err().unwrap(), "Invalid query length");
    }

    #[test]
    fn test_identifier() {
        assert_eq!("a".repeat(MAX_IDENTIFIER_LENGTH).parse::<AddressParam>().unwrap().0.len(), MAX_IDENTIFIER_LENGTH);
        assert!("a".repeat(MAX_IDENTIFIER_LENGTH + 1).parse::<AddressParam>().is_err());
        for address in ["", "../admin", "x?a=b", "a\0b", "a\r\nb", "a b", "' OR 1=1", "0x\u{0430}"] {
            assert!(address.parse::<AddressParam>().is_err(), "{address:?}");
        }
    }

    #[test]
    fn test_identifier_params_accept_real_ids() {
        for address in ["bitcoincash:qpm2qsznhks23z7629mms6s4cwef74vcwvy22gdx6a", "usdt.tether-token.near", "EQC3dNlesgVD8YbAazcauIrXBPfiVhMMr5YYk2in0Mtsz0Bz", "1"] {
            assert_eq!(address.parse::<AddressParam>().unwrap().0, address);
        }
        for asset_id in ["cosmos_ibc/0471F1C4E7AFD3F07702BEF6DC365268D64570F7C1FDC98EA6098DD6DE59817B", "sui_0x2::sui::SUI", "stellar_USDC-GA5ZSEJYB37JRC5AVCIA5MOP4RHTM335X2KGX3IHOJAPP5RE34K4KZVN"] {
            assert_eq!(asset_id.parse::<AssetIdParam>().unwrap().0.to_string(), asset_id);
        }
        for asset_id in ["ethereum_0xBC4CA0EdA7647A8aB7C2061c2E118A18a936f13D::1", "ton_EQC3dNlesgVD8YbAazcauIrXBPfiVhMMr5YYk2in0Mtsz0Bz::EQAqmedq_nTBz7rX6TvASY_kwXxbKexQap_qnsfS4E-qF0dI"] {
            assert_eq!(asset_id.parse::<NftAssetIdParam>().unwrap().0.to_string(), asset_id);
        }
        let transaction_id = "ton_16xgXii8JWX9ujoXY9dmMKOkFry3xvAiY4t9pvx3bRE=";
        assert_eq!(transaction_id.parse::<TransactionIdParam>().unwrap().0.to_string(), transaction_id);
    }
}
