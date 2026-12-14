use model_derive::Model;
use serde::{Deserialize, Serialize};

use crate::{Asset, AssetAssociation, AssetId, AssetMarket, AssetScore, AssetSubtype, AssetType, LinkType, Price, perpetual::PerpetualBasic};

#[derive(Debug, Clone, Serialize, Deserialize, Model)]
#[model(swift = "Sendable")]
#[serde(rename_all = "camelCase")]
pub struct AssetFull {
    pub asset: Asset,
    pub properties: AssetProperties,
    pub score: AssetScore,
    pub tags: Vec<String>,
    pub links: Vec<AssetLink>,
    pub associations: Vec<AssetAssociation>,
    pub perpetuals: Vec<PerpetualBasic>,
    pub price: Option<Price>,
    pub market: Option<AssetMarket>,
}

impl AssetFull {
    pub fn with_rate(self, rate: f64) -> Self {
        Self {
            asset: self.asset,
            properties: self.properties,
            score: self.score,
            tags: self.tags,
            links: self.links,
            associations: self.associations,
            perpetuals: self.perpetuals,
            price: self.price.map(|p| p.with_rate(rate)),
            market: self.market.map(|m| m.with_rate(rate)),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Model)]
#[model(swift = "Sendable")]
#[serde(rename_all = "camelCase")]
pub struct AssetBasic {
    pub asset: Asset,
    pub properties: AssetProperties,
    pub score: AssetScore,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub price: Option<Price>,
}

impl AssetBasic {
    pub fn new(asset: Asset, properties: AssetProperties, score: AssetScore) -> Self {
        Self { asset, properties, score, price: None }
    }

    /// Perpetual assets stay disabled so apps never list them, but their transactions are still stored and notified.
    pub fn is_enabled_for_transactions(&self) -> bool {
        self.properties.is_enabled || self.asset.asset_type == AssetType::PERPETUAL
    }
}

#[derive(Debug, Clone)]
pub struct AssetPriceMetadata {
    pub asset: AssetBasic,
    pub price: Option<Price>,
}

impl AssetPriceMetadata {
    pub fn asset_basic_with_rate(self, rate: f64) -> AssetBasic {
        AssetBasic {
            price: self.price.map(|price| price.with_rate(rate)),
            ..self.asset
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetMarketPrice {
    pub price: Option<Price>,
    pub market: Option<AssetMarket>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prices: Option<Vec<Price>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Model)]
#[model(swift = "Sendable, Equatable")]
#[serde(rename_all = "camelCase")]
pub struct AssetProperties {
    pub is_enabled: bool,
    pub is_buyable: bool,
    pub is_sellable: bool,
    pub is_swapable: bool,
    pub is_stakeable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub staking_apr: Option<f64>,
    pub is_earnable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub earn_apr: Option<f64>,
    pub has_image: bool,
    pub has_candles: bool,
    #[model(skip)]
    pub has_price: bool,
}

impl AssetProperties {
    pub fn default(asset_id: AssetId) -> Self {
        let is_enabled = match asset_id.token_subtype() {
            AssetSubtype::NATIVE => asset_id.chain.has_native_asset(),
            AssetSubtype::TOKEN => !asset_id.is_native_mirror(),
        };
        let is_stakeable = is_enabled && asset_id.is_native() && asset_id.chain.is_stake_supported();
        let is_swapable = is_enabled && asset_id.chain.is_swap_supported();
        Self {
            is_enabled,
            is_buyable: false,
            is_sellable: false,
            is_swapable,
            is_stakeable,
            staking_apr: None,
            is_earnable: false,
            earn_apr: None,
            has_image: false,
            has_candles: false,
            has_price: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Eq, PartialEq, Model)]
#[model(swift = "Sendable, Equatable, Hashable")]
#[serde(rename_all = "camelCase")]
pub struct AssetLink {
    pub name: String,
    pub url: String,
}

impl AssetLink {
    pub fn new(url: &str, link_type: LinkType) -> Self {
        Self {
            name: link_type.as_ref().to_string(),
            url: url.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::DateTime;

    use super::*;
    use crate::{
        Asset, Chain, ChartValuePercentage, PriceProvider,
        asset_constants::{ARC_EURC_ASSET_ID, ARC_USDC_TOKEN_ID, CELO_WETH_TOKEN_ID, HYPERCORE_SPOT_HYPE_ASSET_ID, TEMPO_PATHUSD_ASSET_ID},
    };

    #[test]
    fn negative_rank_native_asset_is_disabled() {
        let properties = AssetProperties::default(AssetId::from_chain(Chain::Tempo));

        assert!(!properties.is_enabled);
        assert!(!properties.is_swapable);
        assert!(AssetProperties::default(TEMPO_PATHUSD_ASSET_ID.clone()).is_swapable);
    }

    #[test]
    fn native_mirror_token_is_disabled() {
        let properties = AssetProperties::default(AssetId::from_token(Chain::Arc, ARC_USDC_TOKEN_ID));

        assert!(!properties.is_enabled);
        assert!(!properties.is_swapable);
        assert!(!AssetProperties::default(HYPERCORE_SPOT_HYPE_ASSET_ID.clone()).is_enabled);
        assert!(AssetProperties::default(AssetId::from_chain(Chain::Arc)).is_enabled);
        assert!(AssetProperties::default(ARC_EURC_ASSET_ID.clone()).is_enabled);
        assert!(AssetProperties::default(AssetId::from_token(Chain::Celo, CELO_WETH_TOKEN_ID)).is_enabled);
    }

    #[test]
    fn test_asset_basic_with_rate() {
        let asset = Asset::mock_btc();
        let price = Price::new(100.0, 5.0, DateTime::now(), PriceProvider::Coingecko);

        let base = AssetPriceMetadata {
            asset: AssetBasic::new(asset.clone(), AssetProperties::default(asset.id.clone()), AssetScore::default()),
            price: Some(price),
        }
        .asset_basic_with_rate(1.0);
        let converted = AssetPriceMetadata {
            asset: AssetBasic::new(asset.clone(), AssetProperties::default(asset.id.clone()), AssetScore::default()),
            price: Some(price),
        }
        .asset_basic_with_rate(2.0);
        let missing = AssetPriceMetadata {
            asset: AssetBasic::new(asset.clone(), AssetProperties::default(asset.id.clone()), AssetScore::default()),
            price: None,
        }
        .asset_basic_with_rate(2.0);

        assert_eq!(base.asset, asset);
        assert_eq!(base.price.as_ref().unwrap().price, price.price);
        assert_eq!(base.price.as_ref().unwrap().price_change_percentage_24h, price.price_change_percentage_24h);
        assert_eq!(converted.price.as_ref().unwrap().price, price.price * 2.0);
        assert_eq!(converted.price.as_ref().unwrap().price_change_percentage_24h, price.price_change_percentage_24h);
        assert!(missing.price.is_none());
    }

    #[test]
    fn test_asset_full_with_rate() {
        let association = AssetAssociation::mock();
        let price = Price::new(100.0, 5.0, DateTime::now(), PriceProvider::Coingecko);
        let market = AssetMarket {
            all_time_high: Some(150.0),
            all_time_high_change_percentage: Some(-30.0),
            all_time_low: Some(1.5),
            all_time_low_change_percentage: Some(6000.0),
            ..AssetMarket::mock()
        };
        let result = AssetFull {
            associations: vec![association.clone()],
            price: Some(price),
            market: Some(market.clone()),
            ..AssetFull::mock()
        }
        .with_rate(2.0);

        assert_eq!(result.associations, vec![association]);
        assert_eq!(result.price, Some(Price { price: 200.0, ..price }));
        assert_eq!(
            result.market,
            Some(AssetMarket {
                market_cap: Some(200.0),
                market_cap_fdv: Some(240.0),
                total_volume: Some(20.0),
                all_time_high: Some(300.0),
                all_time_low: Some(3.0),
                all_time_high_value: Some(ChartValuePercentage { value: 2.2, ..ChartValuePercentage::mock() }),
                all_time_low_value: Some(ChartValuePercentage {
                    value: 1.8,
                    ..ChartValuePercentage::mock_low()
                }),
                ..market
            })
        );
    }
}
