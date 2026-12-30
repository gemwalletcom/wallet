use diesel::prelude::*;
use std::collections::HashMap;

use primitives::{AssetLink, Chain, DateTime, NFTAsset, NFTAssetId, NFTCollection, NFTCollectionId, ReportNft};

use crate::diff;
use crate::models::{NewNftAssetAssociationRow, NewNftAssetRow, NewNftCollectionRow, NftAssetRow, NftCollectionRow, nft_link::NftLinkRow, nft_report::NewNftReportRow};
use crate::repositories::devices_repository::device_row;
use crate::repositories::{Condition, QueryFilter, grouped, in_key_order, matching};
use crate::sql_types::{ChainRow, DateTimeRow, NftAssetIdRow, NftCollectionIdRow};
use crate::{DatabaseClient, DatabaseError, DieselResultExt};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NftCollectionFilter {
    UpdatedSince(DateTime),
    Identifiers(Vec<String>),
}

impl QueryFilter<crate::schema::nft_collections::table> for NftCollectionFilter {
    fn condition(self) -> Condition<crate::schema::nft_collections::table> {
        use crate::schema::nft_collections::dsl::*;
        match self {
            NftCollectionFilter::UpdatedSince(value) => Box::new(updated_at.gt(DateTimeRow::from(value))),
            NftCollectionFilter::Identifiers(values) => Box::new(identifier.eq_any(values)),
        }
    }
}

pub trait NftRepository {
    fn get_nft_asset_ids(&mut self, identifiers: Vec<String>) -> Result<Vec<NFTAssetId>, DatabaseError>;
    fn get_nft_collection_ids(&mut self, identifiers: Vec<String>) -> Result<Vec<NFTCollectionId>, DatabaseError>;
    fn get_nft_assets(&mut self, identifiers: Vec<String>) -> Result<Vec<NFTAsset>, DatabaseError>;
    fn get_nft_asset(&mut self, identifier: &str) -> Result<NFTAsset, DatabaseError>;
    fn get_nft_collections(&mut self, filters: Vec<NftCollectionFilter>) -> Result<Vec<NFTCollection>, DatabaseError>;
    fn get_nft_collection(&mut self, identifier: &str) -> Result<NFTCollection, DatabaseError>;
    fn get_nft_asset_ids_for_address(&mut self, chain: Chain, address: &str) -> Result<Vec<NFTAssetId>, DatabaseError>;
    fn add_nft_collections(&mut self, collections: Vec<NFTCollection>) -> Result<usize, DatabaseError>;
    fn set_nft_collection(&mut self, collection: NFTCollection) -> Result<(), DatabaseError>;
    fn add_nft_assets(&mut self, assets: Vec<NFTAsset>) -> Result<usize, DatabaseError>;
    fn set_nft_asset(&mut self, collection_id: &NFTCollectionId, asset: NFTAsset) -> Result<(), DatabaseError>;
    fn set_nft_asset_associations(&mut self, address: &str, chains: Vec<Chain>, asset_ids: Vec<NFTAssetId>) -> Result<(), DatabaseError>;
    fn get_nft_assets_count_by_addresses(&mut self, addresses: Vec<String>, chains: Vec<Chain>) -> Result<i64, DatabaseError>;
    fn add_nft_report(&mut self, device_id: &str, report: ReportNft) -> Result<usize, DatabaseError>;
}

fn nft_collection_row_ids(client: &mut DatabaseClient, identifiers: Vec<String>) -> Result<HashMap<String, i32>, diesel::result::Error> {
    use crate::schema::nft_collections::dsl::*;
    let rows: Vec<(NftCollectionIdRow, i32)> = nft_collections.filter(identifier.eq_any(identifiers)).select((identifier, id)).load(&mut client.connection)?;
    Ok(rows.into_iter().map(|(value, row_id)| (value.to_string(), row_id)).collect())
}

fn nft_asset_row_ids(client: &mut DatabaseClient, identifiers: Vec<String>) -> Result<Vec<i32>, diesel::result::Error> {
    use crate::schema::nft_assets::dsl::*;
    nft_assets.filter(identifier.eq_any(identifiers)).select(id).load(&mut client.connection)
}

fn wallet_address_row_id(client: &mut DatabaseClient, value: &str) -> Result<Option<i32>, diesel::result::Error> {
    use crate::schema::wallets_addresses::dsl::*;
    wallets_addresses.filter(address.eq(value)).select(id).first(&mut client.connection).optional()
}

fn collections_with_links(client: &mut DatabaseClient, rows: Vec<NftCollectionRow>) -> Result<Vec<NFTCollection>, diesel::result::Error> {
    use crate::schema::nft_collections_links::dsl::*;
    let row_ids: Vec<i32> = rows.iter().map(|row| row.id).collect();
    let links = nft_collections_links.filter(collection_id.eq_any(row_ids)).select(NftLinkRow::as_select()).load(&mut client.connection)?;
    let links_by_collection = grouped(links.into_iter().map(|link| (link.collection_id, link.as_primitive())));
    Ok(rows
        .into_iter()
        .map(|row| {
            let links = links_by_collection.get(&row.id).cloned().unwrap_or_default();
            row.as_primitive(links)
        })
        .collect())
}

fn collection_link_rows(collection_row_id: i32, links: Vec<AssetLink>) -> Vec<NftLinkRow> {
    links.into_iter().filter(|link| !link.url.is_empty()).filter_map(|link| NftLinkRow::from_primitive(collection_row_id, link)).collect()
}

fn add_nft_collections_links(client: &mut DatabaseClient, values: Vec<NftLinkRow>) -> Result<usize, diesel::result::Error> {
    use crate::schema::nft_collections_links::dsl::*;
    diesel::insert_into(nft_collections_links).values(values).on_conflict((collection_id, link_type)).do_nothing().execute(&mut client.connection)
}

fn nft_collection_row_id(client: &mut DatabaseClient, value: &NFTCollectionId) -> Result<i32, DatabaseError> {
    use crate::schema::nft_collections::dsl::*;
    let value = value.to_string();
    nft_collections.filter(identifier.eq(&value)).select(id).first(&mut client.connection).or_not_found_for::<NftCollectionRow>(value)
}

impl NftRepository for DatabaseClient {
    fn get_nft_asset_ids(&mut self, identifiers: Vec<String>) -> Result<Vec<NFTAssetId>, DatabaseError> {
        use crate::schema::nft_assets::dsl::*;
        let rows: Vec<NftAssetIdRow> = nft_assets.filter(identifier.eq_any(identifiers)).select(identifier).load(&mut self.connection)?;
        Ok(rows.into_iter().map(|row| row.0).collect())
    }

    fn get_nft_collection_ids(&mut self, identifiers: Vec<String>) -> Result<Vec<NFTCollectionId>, DatabaseError> {
        use crate::schema::nft_collections::dsl::*;
        let rows: Vec<NftCollectionIdRow> = nft_collections.filter(identifier.eq_any(identifiers)).select(identifier).load(&mut self.connection)?;
        Ok(rows.into_iter().map(|row| row.0).collect())
    }

    fn get_nft_assets(&mut self, identifiers: Vec<String>) -> Result<Vec<NFTAsset>, DatabaseError> {
        use crate::schema::{nft_assets, nft_collections};
        let rows = nft_assets::table
            .inner_join(nft_collections::table)
            .filter(nft_assets::identifier.eq_any(identifiers))
            .select((NftAssetRow::as_select(), nft_collections::identifier))
            .load::<(NftAssetRow, NftCollectionIdRow)>(&mut self.connection)?;
        Ok(rows.into_iter().map(|(asset, collection_id)| asset.as_primitive(collection_id)).collect())
    }

    fn get_nft_asset(&mut self, identifier: &str) -> Result<NFTAsset, DatabaseError> {
        self.get_nft_assets(vec![identifier.to_string()])?.into_iter().next().ok_or_else(|| DatabaseError::not_found("NftAsset", identifier))
    }

    fn get_nft_collections(&mut self, filters: Vec<NftCollectionFilter>) -> Result<Vec<NFTCollection>, DatabaseError> {
        let rows = crate::schema::nft_collections::table.filter(matching(filters)).select(NftCollectionRow::as_select()).load(&mut self.connection)?;
        Ok(collections_with_links(self, rows)?)
    }

    fn get_nft_collection(&mut self, identifier: &str) -> Result<NFTCollection, DatabaseError> {
        self.get_nft_collections(vec![NftCollectionFilter::Identifiers(vec![identifier.to_string()])])?
            .into_iter()
            .next()
            .ok_or_else(|| DatabaseError::not_found("NftCollection", identifier))
    }

    fn get_nft_asset_ids_for_address(&mut self, chain_value: Chain, address_value: &str) -> Result<Vec<NFTAssetId>, DatabaseError> {
        use crate::schema::nft_assets::dsl::{chain, id as asset_row_id, identifier, nft_assets};
        use crate::schema::nft_assets_associations::dsl::{address_id, nft_asset_id, nft_assets_associations};
        use crate::schema::wallets_addresses::dsl::{address, id as wallet_address_row_id, wallets_addresses};
        let rows: Vec<NftAssetIdRow> = nft_assets
            .filter(
                asset_row_id.eq_any(
                    nft_assets_associations
                        .inner_join(wallets_addresses.on(wallet_address_row_id.eq(address_id)))
                        .filter(address.eq(address_value))
                        .select(nft_asset_id),
                ),
            )
            .filter(chain.eq(ChainRow::from(chain_value)))
            .select(identifier)
            .load(&mut self.connection)?;
        Ok(rows.into_iter().map(|row| row.0).collect())
    }

    fn add_nft_collections(&mut self, collections: Vec<NFTCollection>) -> Result<usize, DatabaseError> {
        use crate::schema::nft_collections::dsl::*;
        let collections = in_key_order(collections, |collection| collection.id.to_string());
        let rows: Vec<NewNftCollectionRow> = collections.iter().cloned().map(NewNftCollectionRow::from_primitive).collect();
        let inserted = diesel::insert_into(nft_collections).values(rows).on_conflict_do_nothing().execute(&mut self.connection)?;
        let row_ids = nft_collection_row_ids(self, collections.iter().map(|collection| collection.id.to_string()).collect())?;
        let links: Vec<NftLinkRow> = collections
            .into_iter()
            .filter_map(|collection| row_ids.get(&collection.id.to_string()).map(|&row_id| collection_link_rows(row_id, collection.links)))
            .flatten()
            .collect();
        add_nft_collections_links(self, links)?;
        Ok(inserted)
    }

    fn set_nft_collection(&mut self, collection: NFTCollection) -> Result<(), DatabaseError> {
        use crate::schema::nft_collections::dsl::*;
        use crate::schema::nft_collections_links::dsl::{collection_id, nft_collections_links};
        let links = collection.links.clone();
        let value = NewNftCollectionRow::from_primitive(collection);
        let collection_row_id = diesel::insert_into(nft_collections)
            .values(&value)
            .on_conflict(identifier)
            .do_update()
            .set(&value)
            .returning(id)
            .get_result(&mut self.connection)?;
        diesel::delete(nft_collections_links.filter(collection_id.eq(collection_row_id))).execute(&mut self.connection)?;
        add_nft_collections_links(self, collection_link_rows(collection_row_id, links))?;
        Ok(())
    }

    fn add_nft_assets(&mut self, assets: Vec<NFTAsset>) -> Result<usize, DatabaseError> {
        use crate::schema::nft_assets::dsl::*;
        let assets = in_key_order(assets, |asset| asset.id.to_string());
        let collection_row_ids = nft_collection_row_ids(self, assets.iter().map(|asset| asset.collection_id.to_string()).collect())?;
        let rows: Vec<NewNftAssetRow> = assets
            .into_iter()
            .filter_map(|asset| collection_row_ids.get(&asset.collection_id.to_string()).map(|&row_id| NewNftAssetRow::from_primitive(asset, row_id)))
            .collect();
        if rows.is_empty() {
            return Ok(0);
        }
        Ok(diesel::insert_into(nft_assets).values(rows).on_conflict_do_nothing().execute(&mut self.connection)?)
    }

    fn set_nft_asset(&mut self, collection_identifier: &NFTCollectionId, asset: NFTAsset) -> Result<(), DatabaseError> {
        use crate::schema::nft_assets::dsl::*;
        let collection_row_id = nft_collection_row_id(self, collection_identifier)?;
        let value = NewNftAssetRow::from_primitive(asset, collection_row_id);
        diesel::insert_into(nft_assets).values(&value).on_conflict(identifier).do_update().set(&value).execute(&mut self.connection)?;
        Ok(())
    }

    fn set_nft_asset_associations(&mut self, address: &str, chains: Vec<Chain>, asset_ids: Vec<NFTAssetId>) -> Result<(), DatabaseError> {
        use crate::schema::{nft_assets, nft_assets_associations as associations};
        let Some(address_id) = wallet_address_row_id(self, address)? else {
            return Ok(());
        };
        let asset_ids = nft_asset_row_ids(self, asset_ids.iter().map(ToString::to_string).collect())?;
        let existing = associations::table
            .inner_join(nft_assets::table)
            .filter(associations::address_id.eq(address_id))
            .filter(nft_assets::chain.eq_any(chains.into_iter().map(ChainRow::from).collect::<Vec<_>>()))
            .select(associations::nft_asset_id)
            .load::<i32>(&mut self.connection)?;
        let diff = diff::compare(asset_ids, existing);
        let added = diff.different.into_iter().map(|nft_asset_id| NewNftAssetAssociationRow { address_id, nft_asset_id }).collect::<Vec<_>>();
        diesel::insert_into(associations::table)
            .values(added)
            .on_conflict((associations::address_id, associations::nft_asset_id))
            .do_nothing()
            .execute(&mut self.connection)?;
        if !diff.missing.is_empty() {
            diesel::delete(associations::table.filter(associations::address_id.eq(address_id)).filter(associations::nft_asset_id.eq_any(diff.missing))).execute(&mut self.connection)?;
        }
        Ok(())
    }

    fn add_nft_report(&mut self, device_identifier: &str, report: ReportNft) -> Result<usize, DatabaseError> {
        use crate::schema::nft_reports::dsl::*;
        let device = device_row(self, device_identifier).or_not_found(device_identifier.to_string())?;
        let collection_row_id = nft_collection_row_id(self, &report.collection_id)?;
        let asset_row_id = nft_asset_row_ids(self, report.asset_id.iter().map(ToString::to_string).collect())?.into_iter().next();
        let report = NewNftReportRow {
            device_id: device.id,
            collection_id: collection_row_id,
            nft_asset_id: asset_row_id,
            reason: report.reason.map(|value| value.as_ref().to_string()),
        };
        Ok(diesel::insert_into(nft_reports).values(report).on_conflict_do_nothing().execute(&mut self.connection)?)
    }

    fn get_nft_assets_count_by_addresses(&mut self, addresses: Vec<String>, chains: Vec<Chain>) -> Result<i64, DatabaseError> {
        use crate::schema::nft_assets::dsl::{chain as asset_chain, id as asset_row_id, nft_assets};
        use crate::schema::nft_assets_associations::dsl::*;
        use crate::schema::wallets_addresses::dsl::{address as wallet_address, id as wallet_address_row_id, wallets_addresses};

        if addresses.is_empty() || chains.is_empty() {
            return Ok(0);
        }

        Ok(nft_assets_associations
            .inner_join(nft_assets.on(asset_row_id.eq(nft_asset_id)))
            .inner_join(wallets_addresses.on(wallet_address_row_id.eq(address_id)))
            .filter(wallet_address.eq_any(addresses))
            .filter(asset_chain.eq_any(chains.into_iter().map(ChainRow::from).collect::<Vec<_>>()))
            .select(diesel::dsl::count(nft_asset_id).aggregate_distinct())
            .first(&mut self.connection)?)
    }
}

#[cfg(all(test, feature = "database_integration_tests"))]
mod database_integration_tests {
    use std::collections::HashSet;

    use primitives::currency::Currency;
    use primitives::{AssetLink, Chain, Device, FiatRate, FiatRateProvider, LinkType, NFTAsset, NFTAssetId, NFTCollection, NFTCollectionId, ReportNft};

    use crate::{ChainsRepository, Database, DatabaseError, DevicesRepository, FiatRepository, NewWallet, NftCollectionFilter, NftRepository, WalletsRepository};

    const CONTRACT: &str = "0xnftcontract";
    const OWNER: &str = "0xnftowner";

    fn collection() -> NFTCollection {
        NFTCollection {
            id: NFTCollectionId::new(Chain::Ethereum, CONTRACT),
            contract_address: CONTRACT.to_string(),
            links: vec![AssetLink::new("https://x.com/nft", LinkType::X)],
            ..NFTCollection::mock()
        }
    }

    fn asset(token_id: &str) -> NFTAsset {
        let id = NFTAssetId::new(Chain::Ethereum, CONTRACT, token_id);
        NFTAsset {
            collection_id: id.get_collection_id(),
            id,
            contract_address: Some(CONTRACT.to_string()),
            token_id: token_id.to_string(),
            ..NFTAsset::mock()
        }
    }

    #[tokio::test]
    async fn test_nft_collections_assets_and_associations() {
        let database = Database::mock();
        let collection_id = collection().id.to_string();
        let owned = vec![asset("1").id, asset("2").id];
        let (collections, assets, owned_ids, count, reports) = database
            .run(move |client| -> Result<_, DatabaseError> {
                client.add_chains(vec![Chain::Ethereum])?;
                client.set_fiat_rates(FiatRateProvider::Coingecko, vec![FiatRate { symbol: Currency::USD, rate: 1.0 }])?;
                client.add_nft_collections(vec![collection()])?;
                client.add_nft_assets(vec![asset("1"), asset("2"), asset("3")])?;

                client.add_device(Device {
                    id: "nft-test-device".to_string(),
                    ..Device::mock()
                })?;
                let device_id = client.get_device_record("nft-test-device")?.id;
                let wallet = client.get_or_create_wallet(NewWallet::mock(OWNER))?;
                client.add_subscriptions(device_id, vec![(wallet.id, Chain::Ethereum, OWNER.to_string())])?;
                client.set_nft_asset_associations(OWNER, vec![Chain::Ethereum], owned)?;

                let collections = client.get_nft_collections(vec![NftCollectionFilter::Identifiers(vec![collection_id])])?;
                let assets = client.get_nft_assets(vec![asset("1").id.to_string()])?;
                let owned_ids = client.get_nft_asset_ids_for_address(Chain::Ethereum, OWNER)?;
                let count = client.get_nft_assets_count_by_addresses(vec![OWNER.to_string()], vec![Chain::Ethereum])?;
                let reports = [asset("1").id, asset("unknown").id]
                    .into_iter()
                    .map(|asset_id| {
                        let report = ReportNft {
                            collection_id: collection().id,
                            asset_id: Some(asset_id),
                            reason: None,
                        };
                        client.add_nft_report("nft-test-device", report)
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                client.set_nft_asset_associations(OWNER, vec![Chain::Ethereum], vec![asset("2").id, asset("3").id])?;
                assert_eq!(client.get_nft_asset_ids_for_address(Chain::Ethereum, OWNER)?.into_iter().collect::<HashSet<_>>(), HashSet::from([asset("2").id, asset("3").id]));
                assert!(client.get_nft_collection("unknown").is_err());
                assert_eq!(client.get_nft_collection(&collection().id.to_string())?, collections[0]);
                Ok((collections, assets, owned_ids, count, reports))
            })
            .await
            .unwrap();

        assert_eq!(collections.len(), 1);
        assert_eq!(collections[0].id, collection().id);
        assert_eq!(collections[0].links, collection().links);
        assert_eq!(assets.len(), 1);
        assert_eq!(assets[0].id, asset("1").id);
        assert_eq!(assets[0].collection_id, collection().id);
        assert_eq!(owned_ids.into_iter().collect::<HashSet<_>>(), HashSet::from([asset("1").id, asset("2").id]));
        assert_eq!(count, 2);
        assert_eq!(reports, [1, 1]);
    }
}
