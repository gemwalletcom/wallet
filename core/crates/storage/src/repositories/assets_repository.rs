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
use crate::repositories::{Condition, QueryFilter, matching};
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
    fn get_asset_catalog(&mut self) -> Result<AssetCatalog, DatabaseError>;
}

fn asset_row(client: &mut DatabaseClient, asset_id: &str) -> Result<AssetRow, diesel::result::Error> {
    use crate::schema::assets::dsl::*;
    assets.find(asset_id).select(AssetRow::as_select()).first(&mut client.connection)
}

pub(crate) fn asset_rows(client: &mut DatabaseClient, asset_ids: Vec<String>) -> Result<Vec<AssetRow>, diesel::result::Error> {
    use crate::schema::assets::dsl::*;
    assets.filter(id.eq_any(asset_ids)).select(AssetRow::as_select()).load(&mut client.connection)
}

pub(crate) fn all_asset_ids(client: &mut DatabaseClient) -> Result<Vec<String>, diesel::result::Error> {
    use crate::schema::assets::dsl::*;
    assets.select(id).load(&mut client.connection)
}

pub(crate) fn asset_ids_updated_since(client: &mut DatabaseClient, since: DateTime) -> Result<Vec<String>, diesel::result::Error> {
    use crate::schema::assets::dsl::*;
    assets.filter(updated_at.gt(DateTimeRow::from(since))).select(id).load(&mut client.connection)
}

fn asset_associations(client: &mut DatabaseClient, requested_asset_id: &str) -> Result<Vec<AssetAssociationRow>, diesel::result::Error> {
    use crate::schema::{assets, assets_associations};

    let Some(requested_id) = assets_associations::table
        .filter(assets_associations::asset_id.eq(requested_asset_id))
        .select(assets_associations::id)
        .first::<String>(&mut client.connection)
        .optional()?
    else {
        return Ok(vec![]);
    };

    assets_associations::table
        .inner_join(assets::table.on(assets::id.eq(assets_associations::asset_id)))
        .filter(assets_associations::id.eq(requested_id))
        .filter(assets_associations::asset_id.ne(requested_asset_id))
        .order((assets::rank.desc(), assets_associations::asset_id.asc()))
        .select(AssetAssociationRow::as_select())
        .load(&mut client.connection)
}

impl AssetsRepository for DatabaseClient {
    fn add_assets(&mut self, mut values: Vec<AssetBasic>) -> Result<usize, DatabaseError> {
        use crate::schema::assets::dsl::*;
        if values.is_empty() {
            return Ok(0);
        }
        values.sort_by(|a, b| a.asset.id.cmp(&b.asset.id));
        let rows = values.into_iter().map(|x| NewAssetRow::from_primitive(x.asset, x.score, x.properties)).collect::<Vec<_>>();
        Ok(diesel::insert_into(assets).values(rows).on_conflict_do_nothing().execute(&mut self.connection)?)
    }

    fn update_assets(&mut self, filters: Vec<AssetFilter>, updates: Vec<AssetUpdate>) -> Result<usize, DatabaseError> {
        use crate::schema::assets::dsl::*;
        Ok(updates.into_iter().try_fold(0, |total, update| {
            let target = assets.filter(matching(filters.clone()));
            let updated = match update {
                AssetUpdate::IsEnabled(value) => diesel::update(target.filter(is_enabled.ne(value))).set(is_enabled.eq(value)).execute(&mut self.connection)?,
                AssetUpdate::IsSwappable(value) => diesel::update(target.filter(is_swappable.ne(value))).set(is_swappable.eq(value)).execute(&mut self.connection)?,
                AssetUpdate::IsBuyable(value) => diesel::update(target.filter(is_buyable.ne(value))).set(is_buyable.eq(value)).execute(&mut self.connection)?,
                AssetUpdate::IsSellable(value) => diesel::update(target.filter(is_sellable.ne(value))).set(is_sellable.eq(value)).execute(&mut self.connection)?,
                AssetUpdate::IsStakeable(value) => diesel::update(target.filter(is_stakeable.ne(value))).set(is_stakeable.eq(value)).execute(&mut self.connection)?,
                AssetUpdate::Rank(value) => diesel::update(target.filter(rank.ne(value))).set(rank.eq(value)).execute(&mut self.connection)?,
                AssetUpdate::StakingApr(value) => diesel::update(target.filter(staking_apr.is_distinct_from(value))).set(staking_apr.eq(value)).execute(&mut self.connection)?,
                AssetUpdate::HasImage(value) => diesel::update(target.filter(has_image.ne(value))).set(has_image.eq(value)).execute(&mut self.connection)?,
                AssetUpdate::HasCandles(value) => diesel::update(target.filter(has_candles.ne(value))).set(has_candles.eq(value)).execute(&mut self.connection)?,
                AssetUpdate::HasPrice(value) => diesel::update(target.filter(has_price.ne(value))).set(has_price.eq(value)).execute(&mut self.connection)?,
            };
            Ok::<_, diesel::result::Error>(total + updated)
        })?)
    }

    fn set_assets(&mut self, mut values: Vec<Asset>) -> Result<usize, DatabaseError> {
        use crate::schema::assets::dsl::*;
        use diesel::query_dsl::methods::FilterDsl;
        values.sort_by(|a, b| a.id.cmp(&b.id));
        let rows = values.into_iter().map(NewAssetRow::from_primitive_default).collect::<Vec<_>>();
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
        use crate::schema::assets::dsl::*;
        let ids: Vec<String> = assets.filter(matching(filters)).select(id).load(&mut self.connection)?;
        Ok(ids.into_iter().filter_map(|value| AssetId::new(&value)).collect())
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

    fn get_asset_catalog(&mut self) -> Result<AssetCatalog, DatabaseError> {
        use crate::schema::assets::dsl::*;
        let rows = assets
            .filter(is_enabled.and(is_buyable.or(is_sellable)).or(is_swappable.and(rank.gt(21))))
            .select((id, is_enabled, is_buyable, is_sellable, is_swappable, rank))
            .order((rank.desc(), id.asc()))
            .load::<(String, bool, bool, bool, bool, i32)>(&mut self.connection)?;
        let mut on_ramp = Vec::new();
        let mut off_ramp = Vec::new();
        let mut swap = Vec::new();

        for (asset_id, enabled, buyable, sellable, swappable, asset_rank) in rows {
            if enabled && buyable {
                on_ramp.push(asset_id.clone());
            }
            if enabled && sellable {
                off_ramp.push(asset_id.clone());
            }
            if swappable && asset_rank > 21 {
                swap.push(asset_id);
            }
        }

        Ok(AssetCatalog::new(on_ramp, off_ramp, swap))
    }
}

#[cfg(all(test, feature = "database_integration_tests"))]
mod database_integration_tests {
    use primitives::{Asset, Chain};

    use crate::{AssetFilter, AssetUpdate, AssetsRepository, ChainsRepository, Database, DatabaseError};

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
}
