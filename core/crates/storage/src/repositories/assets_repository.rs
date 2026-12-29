use std::collections::HashMap;
use std::slice;
use std::time::Duration;

use diesel::{prelude::*, upsert::excluded};
use primitives::{Asset, AssetAssociation, AssetAssociationType, AssetBasic, AssetFull, AssetId, AssetIdVecExt, AssetPriceMetadata, AssetType, DateTime, fiat_assets::AssetCatalog};

use crate::models::{AssetAssociationRow, AssetRow, NewAssetRow, PriceRow};
use crate::repositories::assets_links_repository::asset_links;
use crate::repositories::perpetuals_repository::{associated_asset_id, perpetuals_for_asset};
use crate::repositories::prices_repository::primary_price_rows;
use crate::repositories::tag_repository::asset_tag_ids;
use crate::repositories::{Condition, QueryFilter, in_key_order, matching};
use crate::sql_types::DateTimeRow;
use crate::{DatabaseClient, DatabaseError, DieselResultExt};

#[derive(Debug, Clone, PartialEq)]
pub enum AssetUpdate {
    IsEnabled(bool),
    IsSwappable(bool),
    IsBuyable(bool),
    IsSellable(bool),
    IsStakeable(bool),
    Rank(i32),
    StakingApr(Option<f64>),
    HasImage(bool),
    HasCandles(bool),
    HasPrice(bool),
}

#[derive(Debug, Clone, PartialEq)]
pub enum AssetFilter {
    Ids(Vec<String>),
    ExcludeIds(Vec<String>),
    IsEnabled(bool),
    HasPrice(bool),
    Chain(String),
    RankLte(i32),
    RankGt(i32),
    UpdatedSince(DateTime),
}

impl QueryFilter<crate::schema::assets::table> for AssetFilter {
    fn condition(self) -> Condition<crate::schema::assets::table> {
        use crate::schema::assets::dsl::*;
        match self {
            AssetFilter::Ids(values) => Box::new(id.eq_any(values)),
            AssetFilter::ExcludeIds(values) => Box::new(id.ne_all(values)),
            AssetFilter::IsEnabled(value) => Box::new(is_enabled.eq(value)),
            AssetFilter::HasPrice(value) => Box::new(has_price.eq(value)),
            AssetFilter::Chain(value) => Box::new(chain.eq(value)),
            AssetFilter::RankLte(value) => Box::new(rank.le(value)),
            AssetFilter::RankGt(value) => Box::new(rank.gt(value)),
            AssetFilter::UpdatedSince(value) => Box::new(updated_at.gt(DateTimeRow::from(value))),
        }
    }
}

pub trait AssetsRepository {
    fn add_assets(&mut self, values: Vec<AssetBasic>) -> Result<usize, DatabaseError>;
    fn update_assets(&mut self, filters: Vec<AssetFilter>, updates: Vec<AssetUpdate>) -> Result<usize, DatabaseError>;
    fn set_assets(&mut self, values: Vec<Asset>) -> Result<usize, DatabaseError>;
    fn get_assets_by_filter(&mut self, filters: Vec<AssetFilter>) -> Result<Vec<AssetBasic>, DatabaseError>;
    fn get_asset_ids_by_filter(&mut self, filters: Vec<AssetFilter>) -> Result<Vec<AssetId>, DatabaseError>;
    fn get_asset(&mut self, asset_id: &AssetId) -> Result<Asset, DatabaseError>;
    fn set_asset_associations(&mut self, id: &str, values: Vec<AssetAssociation>) -> Result<usize, DatabaseError>;
    fn get_asset_full(&mut self, asset_id: &AssetId, max_age: Duration) -> Result<AssetFull, DatabaseError>;
    fn get_assets(&mut self, asset_ids: Vec<AssetId>) -> Result<Vec<Asset>, DatabaseError>;
    fn get_assets_basic(&mut self, asset_ids: Vec<AssetId>) -> Result<Vec<AssetBasic>, DatabaseError>;
    fn get_assets_with_prices(&mut self, filters: Vec<AssetFilter>, max_age: Duration) -> Result<Vec<AssetPriceMetadata>, DatabaseError>;
    fn get_asset_catalog(&mut self, swap_limit: usize) -> Result<AssetCatalog, DatabaseError>;
}

fn asset_row(client: &mut DatabaseClient, asset_id: &str) -> Result<AssetRow, diesel::result::Error> {
    use crate::schema::assets::dsl::*;
    assets.find(asset_id).select(AssetRow::as_select()).first(&mut client.connection)
}

pub(crate) fn asset_rows(client: &mut DatabaseClient, asset_ids: Vec<String>) -> Result<Vec<AssetRow>, diesel::result::Error> {
    use crate::schema::assets::dsl::*;
    assets.filter(id.eq_any(asset_ids)).select(AssetRow::as_select()).load(&mut client.connection)
}

pub(crate) fn asset_ids(client: &mut DatabaseClient, filters: Vec<AssetFilter>) -> Result<Vec<String>, diesel::result::Error> {
    use crate::schema::assets::dsl::*;
    assets.filter(matching(filters)).select(id).load(&mut client.connection)
}

fn asset_associations(client: &mut DatabaseClient, requested_asset_id: &str) -> Result<Vec<AssetAssociationRow>, diesel::result::Error> {
    use crate::schema::{assets, assets_associations};

    let requested = diesel::alias!(assets_associations as requested);
    let association_ids = requested.filter(requested.field(assets_associations::asset_id).eq(requested_asset_id)).select(requested.field(assets_associations::id));
    assets_associations::table
        .inner_join(assets::table.on(assets::id.eq(assets_associations::asset_id)))
        .filter(assets_associations::id.eq_any(association_ids))
        .filter(assets_associations::asset_id.ne(requested_asset_id))
        .order((assets::rank.desc(), assets_associations::asset_id.asc()))
        .select(AssetAssociationRow::as_select())
        .load(&mut client.connection)
}

impl AssetsRepository for DatabaseClient {
    fn add_assets(&mut self, values: Vec<AssetBasic>) -> Result<usize, DatabaseError> {
        use crate::schema::assets::dsl::*;
        if values.is_empty() {
            return Ok(0);
        }
        let rows = in_key_order(values, |value| value.asset.id.clone())
            .into_iter()
            .map(|x| NewAssetRow::from_primitive(x.asset, x.score, x.properties))
            .collect::<Vec<_>>();
        Ok(diesel::insert_into(assets).values(rows).on_conflict_do_nothing().execute(&mut self.connection)?)
    }

    fn update_assets(&mut self, filters: Vec<AssetFilter>, updates: Vec<AssetUpdate>) -> Result<usize, DatabaseError> {
        use crate::schema::assets::dsl::*;
        Ok(updates.into_iter().try_fold(0, |total, update| {
            let target = assets.filter(matching(filters.clone()));
            macro_rules! set_changed {
                ($column:ident, $value:expr) => {
                    diesel::update(target.filter($column.is_distinct_from($value))).set($column.eq($value)).execute(&mut self.connection)?
                };
            }
            let updated = match update {
                AssetUpdate::IsEnabled(value) => set_changed!(is_enabled, value),
                AssetUpdate::IsSwappable(value) => set_changed!(is_swappable, value),
                AssetUpdate::IsBuyable(value) => set_changed!(is_buyable, value),
                AssetUpdate::IsSellable(value) => set_changed!(is_sellable, value),
                AssetUpdate::IsStakeable(value) => set_changed!(is_stakeable, value),
                AssetUpdate::Rank(value) => set_changed!(rank, value),
                AssetUpdate::StakingApr(value) => set_changed!(staking_apr, value),
                AssetUpdate::HasImage(value) => set_changed!(has_image, value),
                AssetUpdate::HasCandles(value) => set_changed!(has_candles, value),
                AssetUpdate::HasPrice(value) => set_changed!(has_price, value),
            };
            Ok::<_, diesel::result::Error>(total + updated)
        })?)
    }

    fn set_assets(&mut self, values: Vec<Asset>) -> Result<usize, DatabaseError> {
        use crate::schema::assets::dsl::*;
        use diesel::query_dsl::methods::FilterDsl;
        let rows = in_key_order(values, |value| value.id.clone()).into_iter().map(NewAssetRow::from_primitive_default).collect::<Vec<_>>();
        let insert = diesel::insert_into(assets).values(rows).on_conflict(id).do_update().set(rank.eq(excluded(rank)));
        Ok(insert.filter(rank.ne(excluded(rank))).execute(&mut self.connection)?)
    }

    fn get_assets_by_filter(&mut self, filters: Vec<AssetFilter>) -> Result<Vec<AssetBasic>, DatabaseError> {
        Ok(crate::schema::assets::table
            .filter(matching(filters))
            .select(AssetRow::as_select())
            .load(&mut self.connection)?
            .into_iter()
            .map(|x| x.as_basic_primitive())
            .collect())
    }

    fn get_asset_ids_by_filter(&mut self, filters: Vec<AssetFilter>) -> Result<Vec<AssetId>, DatabaseError> {
        Ok(asset_ids(self, filters)?.into_iter().filter_map(|value| AssetId::new(&value)).collect())
    }

    fn get_asset(&mut self, asset_id: &AssetId) -> Result<Asset, DatabaseError> {
        let id = asset_id.to_string();
        Ok(asset_row(self, &id).or_not_found(id.clone())?.as_primitive())
    }

    fn set_asset_associations(&mut self, association_id: &str, values: Vec<AssetAssociation>) -> Result<usize, DatabaseError> {
        use crate::schema::assets_associations::dsl::*;

        if values.is_empty() {
            return Ok(0);
        }

        let rows = values.into_iter().map(|value| AssetAssociationRow::from_primitive(association_id, value)).collect::<Vec<_>>();
        Ok(diesel::insert_into(assets_associations)
            .values(rows)
            .on_conflict(asset_id)
            .do_update()
            .set((id.eq(excluded(id)), association_type.eq(excluded(association_type))))
            .execute(&mut self.connection)?)
    }

    fn get_asset_full(&mut self, asset_id: &AssetId, max_age: Duration) -> Result<AssetFull, DatabaseError> {
        let id = asset_id.to_string();
        let asset = asset_row(self, &id).or_not_found(id.clone())?;
        let price_row = primary_price_rows(self, slice::from_ref(asset_id), max_age)?.into_iter().next().map(|(_, row)| row);
        let market = price_row.as_ref().map(PriceRow::as_market_primitive);
        let price = price_row.as_ref().map(PriceRow::as_primitive);
        let links = asset_links(self, asset_id)?;
        let associations = match asset.asset_type.0 {
            AssetType::PERPETUAL => associated_asset_id(self, asset_id)?
                .map(|asset_id| AssetAssociation {
                    asset_id,
                    association_type: AssetAssociationType::Official,
                })
                .into_iter()
                .collect(),
            AssetType::NATIVE
            | AssetType::ERC20
            | AssetType::BEP20
            | AssetType::SPL
            | AssetType::SPL2022
            | AssetType::TRC20
            | AssetType::TIP20
            | AssetType::TOKEN
            | AssetType::IBC
            | AssetType::JETTON
            | AssetType::SYNTH
            | AssetType::ASA
            | AssetType::SPOT => asset_associations(self, &id)?.into_iter().map(AssetAssociationRow::into_primitive).collect(),
        };
        let tags = asset_tag_ids(self, asset_id)?;
        let perpetuals = perpetuals_for_asset(self, asset_id)?;
        let perpetuals = perpetuals.into_iter().map(|x| x.as_basic()).collect();

        Ok(AssetFull {
            price,
            market,
            asset: asset.as_primitive(),
            properties: asset.as_property_primitive(),
            score: asset.as_score_primitive(),
            links,
            associations,
            tags,
            perpetuals,
        })
    }

    fn get_assets(&mut self, asset_ids: Vec<AssetId>) -> Result<Vec<Asset>, DatabaseError> {
        Ok(asset_rows(self, asset_ids.ids())?.into_iter().map(|x| x.as_primitive()).collect())
    }

    fn get_assets_basic(&mut self, asset_ids: Vec<AssetId>) -> Result<Vec<AssetBasic>, DatabaseError> {
        Ok(asset_rows(self, asset_ids.ids())?.into_iter().map(|x| x.as_basic_primitive()).collect())
    }

    fn get_assets_with_prices(&mut self, filters: Vec<AssetFilter>, max_age: Duration) -> Result<Vec<AssetPriceMetadata>, DatabaseError> {
        let assets: Vec<AssetRow> = crate::schema::assets::table.filter(matching(filters)).select(AssetRow::as_select()).load(&mut self.connection)?;
        let prices = primary_price_rows(self, &assets.iter().map(AssetRow::as_asset_id).collect::<Vec<_>>(), max_age)?
            .into_iter()
            .map(|(asset_id, price)| (asset_id, price.as_primitive()))
            .collect::<HashMap<_, _>>();

        Ok(assets
            .into_iter()
            .map(|asset| {
                let price = prices.get(&asset.as_asset_id()).cloned();
                AssetPriceMetadata { asset: asset.as_basic_primitive(), price }
            })
            .collect())
    }

    fn get_asset_catalog(&mut self, swap_limit: usize) -> Result<AssetCatalog, DatabaseError> {
        use crate::schema::assets::dsl::*;
        let by_rank = (rank.desc(), id.asc());
        let fiat = assets
            .filter(is_enabled.and(is_buyable.or(is_sellable)))
            .select((id, is_buyable, is_sellable))
            .order(by_rank)
            .load::<(String, bool, bool)>(&mut self.connection)?;
        let swappable = assets.filter(is_swappable).select(id).order(by_rank).limit(swap_limit as i64).load(&mut self.connection)?;
        let buyable = fiat.iter().filter(|(_, buyable, _)| *buyable).map(|(asset_id, _, _)| asset_id.clone()).collect();
        let sellable = fiat.into_iter().filter(|(_, _, sellable)| *sellable).map(|(asset_id, _, _)| asset_id).collect();
        Ok(AssetCatalog::new(buyable, sellable, swappable))
    }
}

#[cfg(all(test, feature = "database_integration_tests"))]
mod database_integration_tests {
    use std::collections::HashSet;

    use primitives::{Asset, AssetAssociation, AssetAssociationType, Chain, DAY, DateTime, HOUR, PriceData, PriceProvider};

    use crate::{AssetFilter, AssetUpdate, AssetWithMarket, AssetsRepository, AssetsWithPricesFilter, ChainsRepository, Database, DatabaseClient, DatabaseError, PriceAsset, PricesProvidersRepository, PricesRepository};

    #[tokio::test]
    async fn test_update_assets() {
        let asset = Asset::from_chain(Chain::Ethereum);
        let updates = vec![
            vec![AssetUpdate::IsBuyable(true), AssetUpdate::StakingApr(Some(3.5))],
            vec![AssetUpdate::IsBuyable(true), AssetUpdate::StakingApr(Some(3.5))],
            vec![AssetUpdate::IsBuyable(false), AssetUpdate::StakingApr(None)],
        ];

        let changed = Database::mock()
            .run(move |client| -> Result<_, DatabaseError> {
                let filters = vec![AssetFilter::Ids(vec![asset.id.to_string()])];
                client.add_chains(vec![Chain::Ethereum])?;
                client.set_assets(vec![asset])?;
                client.update_assets(filters.clone(), vec![AssetUpdate::IsBuyable(false), AssetUpdate::StakingApr(None)])?;
                updates.into_iter().map(|updates| client.update_assets(filters.clone(), updates)).collect::<Result<Vec<_>, _>>()
            })
            .await
            .unwrap();

        assert_eq!(changed, vec![2, 0, 2], "an asset that already holds the value is not written");
    }

    #[tokio::test]
    async fn test_get_asset_catalog() {
        let update = |client: &mut DatabaseClient, chain: Chain, updates: Vec<AssetUpdate>| client.update_assets(vec![AssetFilter::Ids(vec![chain.as_asset_id().to_string()])], updates);
        let catalog = Database::mock()
            .run(move |client| {
                let chains = vec![Chain::Ethereum, Chain::Solana, Chain::Bitcoin];
                client.add_chains(chains.clone())?;
                client.set_assets(chains.into_iter().map(Asset::from_chain).collect())?;
                client.update_assets(vec![], vec![AssetUpdate::IsEnabled(false), AssetUpdate::IsSwappable(false)])?;
                update(
                    client,
                    Chain::Ethereum,
                    vec![
                        AssetUpdate::IsEnabled(true),
                        AssetUpdate::IsBuyable(true),
                        AssetUpdate::IsSellable(false),
                        AssetUpdate::IsSwappable(true),
                        AssetUpdate::Rank(21),
                    ],
                )?;
                update(
                    client,
                    Chain::Solana,
                    vec![AssetUpdate::IsEnabled(true), AssetUpdate::IsBuyable(true), AssetUpdate::IsSellable(true), AssetUpdate::IsSwappable(true), AssetUpdate::Rank(22)],
                )?;
                update(client, Chain::Bitcoin, vec![AssetUpdate::IsBuyable(true), AssetUpdate::IsSellable(true), AssetUpdate::IsSwappable(true), AssetUpdate::Rank(90)])?;
                client.get_asset_catalog(2)
            })
            .await
            .unwrap();

        assert_eq!(catalog.fiat_on_ramp_assets.asset_ids, ["solana", "ethereum"]);
        assert_eq!(catalog.fiat_off_ramp_assets.asset_ids, ["solana"]);
        assert_eq!(catalog.swap_assets.asset_ids, ["bitcoin", "solana"]);
    }

    #[tokio::test]
    async fn test_get_asset_full_associations() {
        let association = |chain: Chain| AssetAssociation {
            asset_id: chain.as_asset_id(),
            association_type: AssetAssociationType::Official,
        };
        let (associated, alone) = Database::mock()
            .run(move |client| -> Result<_, DatabaseError> {
                let chains = vec![Chain::Ethereum, Chain::Solana, Chain::Bitcoin, Chain::Tron];
                client.add_chains(chains.clone())?;
                client.set_assets(chains.into_iter().map(Asset::from_chain).collect())?;
                client.set_asset_associations("same", vec![association(Chain::Ethereum), association(Chain::Solana), association(Chain::Bitcoin)])?;
                Ok((client.get_asset_full(&Chain::Ethereum.as_asset_id(), DAY)?, client.get_asset_full(&Chain::Tron.as_asset_id(), DAY)?))
            })
            .await
            .unwrap();

        assert_eq!(
            associated.associations.into_iter().map(|value| value.asset_id).collect::<HashSet<_>>(),
            HashSet::from([Chain::Solana.as_asset_id(), Chain::Bitcoin.as_asset_id()])
        );
        assert!(alone.associations.is_empty());
    }

    #[tokio::test]
    async fn test_get_assets_markets_updated_since() {
        let now = DateTime::now();
        let markets = Database::mock()
            .run(move |client| -> Result<_, DatabaseError> {
                let chains = vec![Chain::Ethereum, Chain::Solana];
                client.add_chains(chains.clone())?;
                client.set_assets(chains.into_iter().map(Asset::from_chain).collect())?;
                client.add_prices_providers(vec![PriceProvider::Coingecko])?;
                let price = PriceData { last_updated_at: now, ..PriceData::mock() };
                let price_id = price.id.clone();
                client.add_prices(vec![price])?;
                client.set_prices_assets(vec![PriceAsset {
                    asset_id: Chain::Ethereum.as_asset_id(),
                    price_id,
                }])?;
                [vec![AssetsWithPricesFilter::UpdatedSince(now + HOUR)], vec![AssetsWithPricesFilter::UpdatedSince(now - HOUR)]]
                    .into_iter()
                    .map(|filters| client.get_assets_markets(filters, DAY))
                    .collect::<Result<Vec<_>, _>>()
            })
            .await
            .unwrap();

        let has_market = |markets: &[AssetWithMarket]| markets.iter().map(|value| (value.asset.asset.id.clone(), value.market.is_some())).collect::<HashSet<_>>();
        assert!(markets[0].is_empty());
        assert_eq!(has_market(&markets[1]), HashSet::from([(Chain::Ethereum.as_asset_id(), true), (Chain::Solana.as_asset_id(), false)]));
    }
}
