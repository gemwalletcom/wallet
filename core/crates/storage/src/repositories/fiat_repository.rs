use diesel::dsl::count_star;
use diesel::helper_types::InnerJoinQuerySource;
use diesel::prelude::*;
use diesel::upsert::excluded;
use primitives::currency::Currency;
use primitives::{Asset, AssetId, DateTime, FiatAsset, FiatProvider, FiatProviderCountry, FiatProviderName, FiatQuoteType, FiatRate, FiatRateProvider, FiatTransaction, FiatTransactionStatus, FiatTransactionUpdate};

use crate::models::*;
use crate::repositories::{Condition, QueryFilter, matching};
use crate::schema::{fiat_assets, fiat_providers, fiat_transactions};
use crate::sql_types::{AssetId as AssetIdRow, Currency as CurrencyRow, DateTimeRow, FiatProviderNameRow};
use crate::{DatabaseClient, DatabaseError, DieselResultExt};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FiatAssetFilter {
    HasAssetId,
    IsEnabled(bool),
    IsEnabledByProvider(bool),
    IsBuyEnabled(bool),
    IsSellEnabled(bool),
    ProviderEnabled(bool),
    ProviderBuyEnabled(bool),
    ProviderSellEnabled(bool),
}

type FiatAssetsWithProviders = InnerJoinQuerySource<fiat_assets::table, fiat_providers::table>;

impl QueryFilter<FiatAssetsWithProviders> for FiatAssetFilter {
    fn condition(self) -> Condition<FiatAssetsWithProviders> {
        match self {
            FiatAssetFilter::HasAssetId => Box::new(fiat_assets::asset_id.is_not_null()),
            FiatAssetFilter::IsEnabled(value) => Box::new(fiat_assets::is_enabled.eq(value)),
            FiatAssetFilter::IsEnabledByProvider(value) => Box::new(fiat_assets::is_enabled_by_provider.eq(value)),
            FiatAssetFilter::IsBuyEnabled(value) => Box::new(fiat_assets::is_buy_enabled.eq(value)),
            FiatAssetFilter::IsSellEnabled(value) => Box::new(fiat_assets::is_sell_enabled.eq(value)),
            FiatAssetFilter::ProviderEnabled(value) => Box::new(fiat_providers::enabled.eq(value)),
            FiatAssetFilter::ProviderBuyEnabled(value) => Box::new(fiat_providers::buy_enabled.eq(value)),
            FiatAssetFilter::ProviderSellEnabled(value) => Box::new(fiat_providers::sell_enabled.eq(value)),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FiatTransactionFilter {
    DeviceId(i32),
    WalletId(i32),
    Provider(FiatProviderName),
    ProviderTransactionId(String),
    WithoutProviderTransactionId,
    QuoteId(String),
}

impl QueryFilter<fiat_transactions::table> for FiatTransactionFilter {
    fn condition(self) -> Condition<fiat_transactions::table> {
        match self {
            FiatTransactionFilter::DeviceId(value) => Box::new(fiat_transactions::device_id.eq(value)),
            FiatTransactionFilter::WalletId(value) => Box::new(fiat_transactions::wallet_id.eq(value)),
            FiatTransactionFilter::Provider(value) => Box::new(fiat_transactions::provider_id.eq(FiatProviderNameRow::from(value))),
            FiatTransactionFilter::ProviderTransactionId(value) => Box::new(fiat_transactions::provider_transaction_id.eq(value).assume_not_null()),
            FiatTransactionFilter::WithoutProviderTransactionId => Box::new(fiat_transactions::provider_transaction_id.is_null()),
            FiatTransactionFilter::QuoteId(value) => Box::new(fiat_transactions::quote_id.eq(value)),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FiatTransactionRecord {
    pub wallet_id: i32,
    pub address_id: i32,
    pub asset_id: AssetId,
    pub transaction_type: FiatQuoteType,
    pub provider: FiatProviderName,
    pub provider_transaction_id: Option<String>,
    pub status: FiatTransactionStatus,
    pub value: Option<String>,
    pub transaction_hash: Option<String>,
    pub quote_id: String,
}

impl FiatTransactionRecord {
    fn from_row(row: FiatTransactionRow) -> Self {
        Self {
            wallet_id: row.wallet_id,
            address_id: row.address_id,
            asset_id: row.asset_id.0,
            transaction_type: row.transaction_type.0,
            provider: row.provider_id.0,
            provider_transaction_id: row.provider_transaction_id,
            status: row.status.0,
            value: row.value,
            transaction_hash: row.transaction_hash,
            quote_id: row.quote_id,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FiatTransactionOwner {
    pub device_id: i32,
    pub wallet_id: i32,
    pub address_id: i32,
    pub country: Option<String>,
}

pub trait FiatRepository {
    fn add_fiat_assets(&mut self, values: Vec<FiatAsset>) -> Result<usize, DatabaseError>;
    fn set_fiat_assets(&mut self, provider: FiatProviderName, values: Vec<FiatAsset>) -> Result<usize, DatabaseError>;
    fn add_fiat_providers(&mut self, providers: Vec<FiatProviderName>) -> Result<usize, DatabaseError>;
    fn set_fiat_providers_enabled(&mut self, providers: Vec<FiatProviderName>, enabled: bool) -> Result<usize, DatabaseError>;
    fn add_fiat_providers_countries(&mut self, values: Vec<FiatProviderCountry>) -> Result<usize, DatabaseError>;
    fn set_fiat_providers_countries(&mut self, provider: FiatProviderName, values: Vec<FiatProviderCountry>) -> Result<usize, DatabaseError>;
    fn get_fiat_providers_countries(&mut self, country_code: &str) -> Result<Vec<FiatProviderCountry>, DatabaseError>;
    fn get_fiat_transactions_by_filter(&mut self, filters: Vec<FiatTransactionFilter>) -> Result<Vec<FiatTransaction>, DatabaseError>;
    fn get_fiat_transactions_count(&mut self, filters: Vec<FiatTransactionFilter>) -> Result<i64, DatabaseError>;
    fn get_fiat_asset_ids_by_filter(&mut self, filters: Vec<FiatAssetFilter>) -> Result<Vec<AssetId>, DatabaseError>;
    fn get_fiat_assets_popular(&mut self, from: DateTime, limit: i64) -> Result<Vec<AssetId>, DatabaseError>;
    fn get_fiat_assets_for_asset_id(&mut self, asset_id: &AssetId) -> Result<Vec<FiatAsset>, DatabaseError>;
    fn get_asset_by_fiat_code(&mut self, provider: FiatProviderName, code: &str) -> Result<Asset, DatabaseError>;
    fn set_fiat_rates(&mut self, provider: FiatRateProvider, rates: Vec<FiatRate>) -> Result<usize, DatabaseError>;
    fn set_fiat_rates_enabled(&mut self, currencies: Vec<Currency>, enabled: bool) -> Result<usize, DatabaseError>;
    fn get_fiat_rates(&mut self) -> Result<Vec<FiatRate>, DatabaseError>;
    fn get_fiat_rate(&mut self, currency: &Currency) -> Result<FiatRate, DatabaseError>;
    fn get_fiat_providers(&mut self) -> Result<Vec<FiatProvider>, DatabaseError>;
    fn update_fiat_provider_payment_methods(&mut self, provider_id: FiatProviderName, values: serde_json::Value) -> Result<usize, DatabaseError>;
    fn update_fiat_transaction(&mut self, provider: FiatProviderName, update: FiatTransactionUpdate) -> Result<(FiatTransactionRecord, FiatTransactionRecord), DatabaseError>;
    fn add_fiat_transaction(&mut self, transaction: FiatTransaction, device_id: i32, wallet_id: i32, address_id: i32) -> Result<usize, DatabaseError>;
    fn get_fiat_transaction_owner(&mut self, provider: FiatProviderName, address: &str) -> Result<FiatTransactionOwner, DatabaseError>;
}

fn add_fiat_assets(client: &mut DatabaseClient, values: Vec<FiatAssetRow>) -> Result<usize, diesel::result::Error> {
    use crate::schema::fiat_assets::dsl::*;
    diesel::insert_into(fiat_assets)
        .values(values)
        .on_conflict(id)
        .do_update()
        .set((
            asset_id.eq(excluded(asset_id)),
            symbol.eq(excluded(symbol)),
            network.eq(excluded(network)),
            token_id.eq(excluded(token_id)),
            unsupported_countries.eq(excluded(unsupported_countries)),
            buy_limits.eq(excluded(buy_limits)),
            sell_limits.eq(excluded(sell_limits)),
            is_buy_enabled.eq(excluded(is_buy_enabled)),
            is_sell_enabled.eq(excluded(is_sell_enabled)),
            is_enabled_by_provider.eq(excluded(is_enabled_by_provider)),
        ))
        .execute(&mut client.connection)
}

fn add_fiat_providers_countries(client: &mut DatabaseClient, values: Vec<FiatProviderCountryRow>) -> Result<usize, diesel::result::Error> {
    use crate::schema::fiat_providers_countries::dsl::*;
    use diesel::query_dsl::methods::FilterDsl;
    diesel::insert_into(fiat_providers_countries)
        .values(values)
        .on_conflict(id)
        .do_update()
        .set((country.eq(excluded(country)), is_allowed.eq(excluded(is_allowed))))
        .filter(country.ne(excluded(country)).or(is_allowed.ne(excluded(is_allowed))))
        .execute(&mut client.connection)
}

fn find_fiat_transaction(client: &mut DatabaseClient, filters: Vec<FiatTransactionFilter>) -> Result<Option<FiatTransactionRow>, diesel::result::Error> {
    use crate::schema::fiat_transactions::dsl::*;

    fiat_transactions
        .filter(matching(filters))
        .order((created_at.desc(), id.desc()))
        .select(FiatTransactionRow::as_select())
        .first(&mut client.connection)
        .optional()
}

fn update_fiat_transaction_by_id(
    client: &mut DatabaseClient,
    existing: FiatTransactionRow,
    update: &FiatTransactionUpdate,
    provider_transaction_id_value: Option<String>,
) -> Result<(FiatTransactionRow, FiatTransactionRow), diesel::result::Error> {
    use crate::schema::fiat_transactions::dsl::*;

    if !existing.status.0.accepts(update.status) {
        return Ok((existing.clone(), existing));
    }

    let updated = diesel::update(fiat_transactions.find(existing.id))
        .set(UpdateFiatTransactionRow::from_primitive(update, provider_transaction_id_value))
        .returning(FiatTransactionRow::as_returning())
        .get_result(&mut client.connection)?;
    Ok((existing, updated))
}

impl FiatRepository for DatabaseClient {
    fn add_fiat_assets(&mut self, values: Vec<FiatAsset>) -> Result<usize, DatabaseError> {
        let rows = values.into_iter().map(FiatAssetRow::from_primitive).collect::<Result<Vec<_>, _>>()?;
        Ok(add_fiat_assets(self, rows)?)
    }

    fn set_fiat_assets(&mut self, provider_name: FiatProviderName, values: Vec<FiatAsset>) -> Result<usize, DatabaseError> {
        use crate::schema::fiat_assets::dsl::*;
        let rows = values.into_iter().map(FiatAssetRow::from_primitive).collect::<Result<Vec<_>, _>>()?;
        if rows.is_empty() {
            return Ok(0);
        }
        let ids: Vec<String> = rows.iter().map(|row| row.id.clone()).collect();
        add_fiat_assets(self, rows)?;
        Ok(
            diesel::update(fiat_assets.filter(provider.eq(FiatProviderNameRow::from(provider_name))).filter(is_enabled_by_provider.eq(true)).filter(id.ne_all(ids)))
                .set(is_enabled_by_provider.eq(false))
                .execute(&mut self.connection)?,
        )
    }

    fn add_fiat_providers(&mut self, providers: Vec<FiatProviderName>) -> Result<usize, DatabaseError> {
        let rows = providers.into_iter().map(FiatProviderRow::from_primitive).collect::<Vec<_>>();
        Ok(diesel::insert_into(fiat_providers::table).values(rows).on_conflict_do_nothing().execute(&mut self.connection)?)
    }

    fn set_fiat_providers_enabled(&mut self, providers: Vec<FiatProviderName>, enabled_value: bool) -> Result<usize, DatabaseError> {
        use crate::schema::fiat_providers::dsl::*;
        let providers: Vec<FiatProviderNameRow> = providers.into_iter().map(FiatProviderNameRow::from).collect();
        Ok(diesel::update(fiat_providers.filter(id.eq_any(providers)).filter(enabled.ne(enabled_value)))
            .set(enabled.eq(enabled_value))
            .execute(&mut self.connection)?)
    }

    fn add_fiat_providers_countries(&mut self, values: Vec<FiatProviderCountry>) -> Result<usize, DatabaseError> {
        Ok(add_fiat_providers_countries(self, values.into_iter().map(FiatProviderCountryRow::from_primitive).collect())?)
    }

    fn set_fiat_providers_countries(&mut self, provider_name: FiatProviderName, values: Vec<FiatProviderCountry>) -> Result<usize, DatabaseError> {
        use crate::schema::fiat_providers_countries::dsl::*;
        let rows: Vec<FiatProviderCountryRow> = values.into_iter().map(FiatProviderCountryRow::from_primitive).collect();
        if rows.is_empty() {
            return Ok(0);
        }
        let ids: Vec<String> = rows.iter().map(|row| row.id.clone()).collect();
        add_fiat_providers_countries(self, rows)?;
        Ok(
            diesel::update(fiat_providers_countries.filter(provider.eq(FiatProviderNameRow::from(provider_name))).filter(is_allowed.eq(true)).filter(id.ne_all(ids)))
                .set(is_allowed.eq(false))
                .execute(&mut self.connection)?,
        )
    }

    fn get_fiat_providers_countries(&mut self, country_code: &str) -> Result<Vec<FiatProviderCountry>, DatabaseError> {
        use crate::schema::fiat_providers_countries::dsl::*;
        let rows = fiat_providers_countries.filter(country.eq(country_code)).select(FiatProviderCountryRow::as_select()).load(&mut self.connection)?;
        Ok(rows.into_iter().map(|row| row.as_primitive()).collect())
    }

    fn get_fiat_transactions_by_filter(&mut self, filters: Vec<FiatTransactionFilter>) -> Result<Vec<FiatTransaction>, DatabaseError> {
        fiat_transactions::table
            .filter(matching(filters))
            .order(fiat_transactions::created_at.desc())
            .select(FiatTransactionRow::as_select())
            .load(&mut self.connection)?
            .into_iter()
            .map(|row| row.as_primitive())
            .collect()
    }

    fn get_fiat_transactions_count(&mut self, filters: Vec<FiatTransactionFilter>) -> Result<i64, DatabaseError> {
        Ok(fiat_transactions::table.filter(matching(filters)).count().get_result(&mut self.connection)?)
    }

    fn get_fiat_asset_ids_by_filter(&mut self, filters: Vec<FiatAssetFilter>) -> Result<Vec<AssetId>, DatabaseError> {
        let ids = fiat_assets::table
            .inner_join(fiat_providers::table)
            .filter(matching(filters))
            .select(fiat_assets::asset_id)
            .distinct()
            .load::<Option<AssetIdRow>>(&mut self.connection)?;
        Ok(ids.into_iter().flatten().map(Into::into).collect())
    }

    fn get_fiat_assets_popular(&mut self, from: DateTime, limit: i64) -> Result<Vec<AssetId>, DatabaseError> {
        use crate::schema::fiat_transactions::dsl::*;
        let ids = fiat_transactions
            .filter(created_at.gt(DateTimeRow::from(from)))
            .select(asset_id)
            .group_by(asset_id)
            .order_by(count_star().desc())
            .limit(limit)
            .load::<AssetIdRow>(&mut self.connection)?;
        Ok(ids.into_iter().map(Into::into).collect())
    }

    fn get_fiat_assets_for_asset_id(&mut self, asset_id: &AssetId) -> Result<Vec<FiatAsset>, DatabaseError> {
        let rows = fiat_assets::table
            .inner_join(fiat_providers::table)
            .filter(fiat_providers::enabled.eq(true))
            .filter(fiat_assets::asset_id.eq(asset_id.to_string()))
            .select(FiatAssetRow::as_select())
            .load(&mut self.connection)?;
        Ok(rows.iter().map(FiatAssetRow::as_primitive).collect())
    }

    fn get_asset_by_fiat_code(&mut self, provider: FiatProviderName, code: &str) -> Result<Asset, DatabaseError> {
        use crate::schema::assets;

        let asset = fiat_assets::table
            .inner_join(assets::table)
            .filter(fiat_assets::provider.eq(FiatProviderNameRow::from(provider)))
            .filter(fiat_assets::code.eq(code))
            .select(AssetRow::as_select())
            .first(&mut self.connection)
            .or_not_found(code.to_string())?;
        Ok(asset.as_primitive())
    }

    fn set_fiat_rates(&mut self, provider: FiatRateProvider, rates: Vec<FiatRate>) -> Result<usize, DatabaseError> {
        use crate::schema::fiat_rates::dsl;
        use diesel::query_dsl::methods::FilterDsl;
        let rows = rates.into_iter().map(|rate| FiatRateRow::from_primitive(rate, provider)).collect::<Vec<_>>();
        Ok(diesel::insert_into(dsl::fiat_rates)
            .values(&rows)
            .on_conflict(dsl::id)
            .do_update()
            .set(dsl::rate.eq(excluded(dsl::rate)))
            .filter(dsl::provider.eq(excluded(dsl::provider)).and(dsl::rate.ne(excluded(dsl::rate))))
            .execute(&mut self.connection)?)
    }

    fn set_fiat_rates_enabled(&mut self, currencies: Vec<Currency>, enabled: bool) -> Result<usize, DatabaseError> {
        use crate::schema::fiat_rates::dsl::*;
        let currencies: Vec<CurrencyRow> = currencies.into_iter().map(CurrencyRow).collect();
        Ok(diesel::update(fiat_rates.filter(id.eq_any(currencies)).filter(is_enabled.ne(enabled)))
            .set(is_enabled.eq(enabled))
            .execute(&mut self.connection)?)
    }

    fn get_fiat_rates(&mut self) -> Result<Vec<FiatRate>, DatabaseError> {
        use crate::schema::fiat_rates::dsl::*;
        let rows = fiat_rates.filter(is_enabled.eq(true)).select(FiatRateRow::as_select()).load(&mut self.connection)?;
        Ok(rows.into_iter().map(|row| row.as_primitive()).collect())
    }

    fn get_fiat_rate(&mut self, currency: &Currency) -> Result<FiatRate, DatabaseError> {
        use crate::schema::fiat_rates::dsl::*;
        let row = fiat_rates
            .find(CurrencyRow(currency.clone()))
            .filter(is_enabled.eq(true))
            .select(FiatRateRow::as_select())
            .first(&mut self.connection)
            .or_not_found(currency.to_string())?;
        Ok(row.as_primitive())
    }

    fn get_fiat_providers(&mut self) -> Result<Vec<FiatProvider>, DatabaseError> {
        use crate::schema::fiat_providers::dsl::*;
        let rows = fiat_providers.select(FiatProviderRow::as_select()).load(&mut self.connection)?;
        Ok(rows.iter().map(FiatProviderRow::as_primitive).collect())
    }

    fn update_fiat_provider_payment_methods(&mut self, provider_id_value: FiatProviderName, values: serde_json::Value) -> Result<usize, DatabaseError> {
        use crate::schema::fiat_providers::dsl::*;
        Ok(diesel::update(fiat_providers.filter(id.eq(FiatProviderNameRow::from(provider_id_value))))
            .set(payment_methods.eq(values))
            .execute(&mut self.connection)?)
    }

    fn update_fiat_transaction(&mut self, provider: FiatProviderName, update: FiatTransactionUpdate) -> Result<(FiatTransactionRecord, FiatTransactionRecord), DatabaseError> {
        let (previous, updated) = update_fiat_transaction(self, provider, &update).or_not_found_for::<FiatTransactionRow>(update.transaction_id.clone())?;
        Ok((FiatTransactionRecord::from_row(previous), FiatTransactionRecord::from_row(updated)))
    }

    fn add_fiat_transaction(&mut self, transaction: FiatTransaction, device_id_value: i32, wallet_id_value: i32, address_id_value: i32) -> Result<usize, DatabaseError> {
        use crate::schema::fiat_transactions::dsl::*;

        let transaction = NewFiatTransactionRow::new(transaction, device_id_value, wallet_id_value, address_id_value);
        Ok(diesel::insert_into(fiat_transactions).values(&transaction).on_conflict_do_nothing().execute(&mut self.connection)?)
    }

    fn get_fiat_transaction_owner(&mut self, provider: FiatProviderName, address: &str) -> Result<FiatTransactionOwner, DatabaseError> {
        use crate::schema::wallets_addresses;

        let row = fiat_transactions::table
            .inner_join(wallets_addresses::table)
            .filter(fiat_transactions::provider_id.eq(FiatProviderNameRow::from(provider)))
            .filter(wallets_addresses::address.eq(address))
            .order(fiat_transactions::created_at.desc())
            .select(FiatTransactionRow::as_select())
            .first(&mut self.connection)
            .or_not_found_internal(address.to_string())?;
        Ok(FiatTransactionOwner {
            device_id: row.device_id,
            wallet_id: row.wallet_id,
            address_id: row.address_id,
            country: row.country,
        })
    }
}

fn update_fiat_transaction(client: &mut DatabaseClient, provider: FiatProviderName, update: &FiatTransactionUpdate) -> Result<(FiatTransactionRow, FiatTransactionRow), diesel::result::Error> {
    let linked_id = update.provider_transaction_id.as_deref();
    let is_provider = FiatTransactionFilter::Provider(provider);
    let is_linked_to = |id: &str| vec![is_provider.clone(), FiatTransactionFilter::ProviderTransactionId(id.to_string())];
    let is_quote = vec![is_provider.clone(), FiatTransactionFilter::QuoteId(update.transaction_id.clone())];

    if let Some(existing) = find_fiat_transaction(client, is_linked_to(&update.transaction_id))? {
        return update_fiat_transaction_by_id(client, existing, update, None);
    }
    if let Some(linked_id) = linked_id {
        if let Some(existing) = find_fiat_transaction(client, is_linked_to(linked_id))? {
            return update_fiat_transaction_by_id(client, existing, update, None);
        }
        if let Some(existing) = find_fiat_transaction(client, [is_quote.clone(), vec![FiatTransactionFilter::WithoutProviderTransactionId]].concat())? {
            return update_fiat_transaction_by_id(client, existing, update, Some(linked_id.to_string()));
        }
    }

    let existing = find_fiat_transaction(client, is_quote)?.ok_or(diesel::result::Error::NotFound)?;
    let Some(linked_id) = linked_id else {
        return update_fiat_transaction_by_id(client, existing, update, None);
    };
    let new_row = NewFiatTransactionRow::from_existing(&existing, update, linked_id.to_string());
    let inserted = diesel::insert_into(fiat_transactions::table)
        .values(&new_row)
        .returning(FiatTransactionRow::as_returning())
        .get_result(&mut client.connection)?;
    Ok((existing, inserted))
}

#[cfg(all(test, feature = "database_integration_tests"))]
mod database_integration_tests {
    use std::collections::BTreeSet;

    use primitives::{Asset, AssetId, Chain, Currency, Device, FiatAsset, FiatProviderCountry, FiatProviderName, FiatRate, FiatRateProvider, FiatTransaction, FiatTransactionStatus, FiatTransactionUpdate};

    use crate::{AssetsRepository, ChainsRepository, Database, DatabaseError, DevicesRepository, FiatAssetFilter, FiatRepository, FiatTransactionFilter, FiatTransactionOwner, NewWallet, WalletsRepository};

    const PROVIDER: FiatProviderName = FiatProviderName::MoonPay;

    fn fiat_asset(code: &str) -> FiatAsset {
        FiatAsset {
            id: code.to_string(),
            asset_id: Some(AssetId::from_chain(Chain::Ethereum)),
            provider: PROVIDER,
            symbol: "ETH".to_string(),
            network: None,
            token_id: None,
            enabled: true,
            is_buy_enabled: true,
            is_sell_enabled: true,
            unsupported_countries: Default::default(),
            buy_limits: vec![],
            sell_limits: vec![],
        }
    }

    fn country(alpha2: &str) -> FiatProviderCountry {
        FiatProviderCountry {
            provider: PROVIDER,
            alpha2: alpha2.to_string(),
            is_allowed: true,
        }
    }

    #[tokio::test]
    async fn test_sync_fiat_assets_disables_missing_assets() {
        let database = Database::mock();
        let assets = database
            .run(|client| -> Result<_, DatabaseError> {
                client.add_chains(vec![Chain::Ethereum])?;
                client.add_assets(vec![Asset::from_chain(Chain::Ethereum).as_basic_primitive()])?;
                client.add_fiat_providers(vec![PROVIDER])?;
                client.set_fiat_providers_enabled(vec![PROVIDER], true)?;
                client.set_fiat_assets(PROVIDER, vec![fiat_asset("test_keep"), fiat_asset("test_drop")])?;
                client.set_fiat_assets(PROVIDER, vec![fiat_asset("test_keep")])?;
                client.get_fiat_assets_for_asset_id(&AssetId::from_chain(Chain::Ethereum))
            })
            .await
            .unwrap();

        let enabled = |code: &str| assets.iter().find(|asset| asset.provider == PROVIDER && asset.id == code).map(|asset| asset.enabled);
        assert_eq!(enabled("test_keep"), Some(true));
        assert_eq!(enabled("test_drop"), Some(false));
        assert_eq!(database.run(|client| client.set_fiat_assets(PROVIDER, vec![])).await.unwrap(), 0);
    }

    #[tokio::test]
    async fn test_get_fiat_asset_ids_by_filter() {
        let ids = Database::mock()
            .run(|client| -> Result<_, DatabaseError> {
                let chains = vec![Chain::Ethereum, Chain::Bitcoin];
                client.add_chains(chains.clone())?;
                client.add_assets(chains.into_iter().map(|chain| Asset::from_chain(chain).as_basic_primitive()).collect())?;
                client.add_fiat_providers(vec![PROVIDER])?;
                client.set_fiat_providers_enabled(vec![PROVIDER], true)?;
                let bitcoin = FiatAsset {
                    asset_id: Some(AssetId::from_chain(Chain::Bitcoin)),
                    is_sell_enabled: false,
                    ..fiat_asset("btc")
                };
                let unknown = FiatAsset { asset_id: None, ..fiat_asset("unknown") };
                client.set_fiat_assets(PROVIDER, vec![fiat_asset("eth"), fiat_asset("eth_base"), bitcoin, unknown])?;
                [
                    vec![FiatAssetFilter::HasAssetId, FiatAssetFilter::ProviderEnabled(true), FiatAssetFilter::IsBuyEnabled(true)],
                    vec![FiatAssetFilter::IsSellEnabled(true)],
                    vec![FiatAssetFilter::ProviderEnabled(false)],
                ]
                .into_iter()
                .map(|filters| Ok(client.get_fiat_asset_ids_by_filter(filters)?.into_iter().collect::<BTreeSet<_>>()))
                .collect::<Result<Vec<_>, DatabaseError>>()
            })
            .await
            .unwrap();

        let (ethereum, bitcoin) = (AssetId::from_chain(Chain::Ethereum), AssetId::from_chain(Chain::Bitcoin));
        assert_eq!(ids, [BTreeSet::from([ethereum.clone(), bitcoin]), BTreeSet::from([ethereum]), BTreeSet::new()]);
    }

    #[tokio::test]
    async fn test_get_asset_by_fiat_code() {
        let database = Database::mock();
        let (asset, unsupported, other_provider) = database
            .run(|client| -> Result<_, DatabaseError> {
                client.add_chains(vec![Chain::Ethereum])?;
                client.add_assets(vec![Asset::from_chain(Chain::Ethereum).as_basic_primitive()])?;
                client.add_fiat_providers(vec![PROVIDER, FiatProviderName::Banxa])?;
                let unsupported = FiatAsset {
                    asset_id: None,
                    ..fiat_asset("test_unsupported")
                };
                client.set_fiat_assets(PROVIDER, vec![fiat_asset("test_eth"), unsupported])?;
                Ok((
                    client.get_asset_by_fiat_code(PROVIDER, "test_eth")?,
                    client.get_asset_by_fiat_code(PROVIDER, "test_unsupported"),
                    client.get_asset_by_fiat_code(FiatProviderName::Banxa, "test_eth"),
                ))
            })
            .await
            .unwrap();

        assert_eq!(asset.id, AssetId::from_chain(Chain::Ethereum));
        assert!(unsupported.unwrap_err().is_not_found());
        assert!(other_provider.unwrap_err().is_not_found());
    }

    #[tokio::test]
    async fn test_sync_fiat_providers_countries_disallows_missing_countries() {
        let database = Database::mock();
        let (fr, de) = database
            .run(|client| -> Result<_, DatabaseError> {
                client.add_fiat_providers(vec![PROVIDER])?;
                client.set_fiat_providers_countries(PROVIDER, vec![country("FR"), country("DE")])?;
                client.set_fiat_providers_countries(PROVIDER, vec![country("FR")])?;
                Ok((client.get_fiat_providers_countries("FR")?, client.get_fiat_providers_countries("DE")?))
            })
            .await
            .unwrap();

        let allowed = |countries: &[FiatProviderCountry]| countries.iter().find(|country| country.provider == PROVIDER).map(|country| country.is_allowed);
        assert!(fr.iter().all(|country| country.alpha2 == "FR"));
        assert_eq!(allowed(&fr), Some(true));
        assert_eq!(allowed(&de), Some(false));
    }

    fn status_update(status: FiatTransactionStatus) -> FiatTransactionUpdate {
        FiatTransactionUpdate {
            transaction_id: "tx_123".to_string(),
            provider_transaction_id: None,
            status,
            transaction_hash: None,
            fiat_amount: None,
            fiat_currency: None,
            reason: None,
        }
    }

    async fn apply_updates(provider_transaction_id: Option<String>, updates: Vec<FiatTransactionUpdate>) -> (FiatTransaction, Vec<FiatTransactionStatus>) {
        Database::mock()
            .run(move |client| -> Result<_, DatabaseError> {
                client.add_chains(vec![Chain::Ethereum])?;
                client.add_assets(vec![Asset::from_chain(Chain::Ethereum).as_basic_primitive()])?;
                client.add_fiat_providers(vec![PROVIDER])?;
                client.set_fiat_rates(FiatRateProvider::Coingecko, vec![FiatRate { symbol: Currency::USD, rate: 1.0 }])?;
                client.add_device(Device {
                    id: "fiat-test-device".to_string(),
                    ..Device::mock()
                })?;
                let device_id = client.get_device_record("fiat-test-device")?.id;
                let wallet = client.get_or_create_wallet(NewWallet::mock("0xfiat"))?;
                let address_id = client.add_wallet_addresses(vec!["0xfiat".to_string()])?["0xfiat"];
                let transaction = FiatTransaction {
                    asset_id: AssetId::from_chain(Chain::Ethereum),
                    provider_transaction_id,
                    ..FiatTransaction::mock()
                };
                client.add_fiat_transaction(transaction, device_id, wallet.id, address_id)?;
                let mut previous = Vec::new();
                for update in updates {
                    previous.push(client.update_fiat_transaction(PROVIDER, update)?.0.status);
                }
                Ok((client.get_fiat_transactions_by_filter(vec![FiatTransactionFilter::DeviceId(device_id)])?.remove(0), previous))
            })
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn test_get_fiat_transaction_owner() {
        let database = Database::mock();
        let (owner, expected, other_provider, other_address, missing_update) = database
            .run(|client| -> Result<_, DatabaseError> {
                client.add_chains(vec![Chain::Ethereum])?;
                client.add_assets(vec![Asset::from_chain(Chain::Ethereum).as_basic_primitive()])?;
                client.add_fiat_providers(vec![PROVIDER])?;
                client.set_fiat_rates(FiatRateProvider::Coingecko, vec![FiatRate { symbol: Currency::USD, rate: 1.0 }])?;
                client.add_device(Device {
                    id: "fiat-owner-device".to_string(),
                    ..Device::mock()
                })?;
                let device_id = client.get_device_record("fiat-owner-device")?.id;
                let wallet_id = client.get_or_create_wallet(NewWallet::mock("0xowner"))?.id;
                let address_id = client.add_wallet_addresses(vec!["0xowner".to_string()])?["0xowner"];
                let transaction = FiatTransaction {
                    asset_id: AssetId::from_chain(Chain::Ethereum),
                    ..FiatTransaction::mock()
                };
                client.add_fiat_transaction(transaction, device_id, wallet_id, address_id)?;
                Ok((
                    client.get_fiat_transaction_owner(PROVIDER, "0xowner")?,
                    FiatTransactionOwner {
                        device_id,
                        wallet_id,
                        address_id,
                        country: Some("US".to_string()),
                    },
                    client.get_fiat_transaction_owner(FiatProviderName::Banxa, "0xowner"),
                    client.get_fiat_transaction_owner(PROVIDER, "0xstranger"),
                    client.update_fiat_transaction(PROVIDER, FiatTransactionUpdate::mock("missing", FiatTransactionStatus::Complete, None)),
                ))
            })
            .await
            .unwrap();

        assert_eq!(owner, expected);
        assert!(other_provider.unwrap_err().is_not_found());
        assert!(other_address.unwrap_err().is_not_found());
        assert!(missing_update.unwrap_err().is_not_found());
    }

    #[tokio::test]
    async fn test_update_fiat_transaction_keeps_completed_status() {
        use FiatTransactionStatus::*;

        for (first, late, expected) in [(Complete, Pending, Complete), (Complete, Unknown, Complete), (Pending, Complete, Complete), (Failed, Pending, Failed)] {
            let (transaction, _) = apply_updates(Some("tx_123".to_string()), vec![status_update(first), status_update(late)]).await;

            assert_eq!(transaction.status, expected, "{first:?} then {late:?}");
        }
    }

    #[tokio::test]
    async fn test_update_fiat_transaction_late_event_keeps_fields() {
        let complete = FiatTransactionUpdate {
            transaction_hash: Some("0xhash".to_string()),
            fiat_amount: Some(150.0),
            fiat_currency: Some("EUR".to_string()),
            reason: None,
            ..status_update(FiatTransactionStatus::Complete)
        };

        let late = FiatTransactionUpdate {
            transaction_hash: Some("0xlate".to_string()),
            fiat_amount: Some(90.0),
            fiat_currency: Some("USD".to_string()),
            reason: None,
            ..status_update(FiatTransactionStatus::Pending)
        };

        let (transaction, _) = apply_updates(Some("tx_123".to_string()), vec![complete, late]).await;

        assert_eq!(transaction.status, FiatTransactionStatus::Complete);
        assert_eq!(transaction.transaction_hash.as_deref(), Some("0xhash"));
        assert_eq!(transaction.fiat_amount, 150.0);
        assert_eq!(transaction.fiat_currency, "EUR");
    }

    #[tokio::test]
    async fn test_update_fiat_transaction_links_quote_and_keeps_completed_status() {
        let link = FiatTransactionUpdate {
            transaction_id: "quote_123".to_string(),
            provider_transaction_id: Some("tx_456".to_string()),
            ..status_update(FiatTransactionStatus::Complete)
        };
        let late = FiatTransactionUpdate {
            transaction_id: "tx_456".to_string(),
            ..status_update(FiatTransactionStatus::Pending)
        };

        let (transaction, _) = apply_updates(None, vec![link, late]).await;

        assert_eq!(transaction.provider_transaction_id.as_deref(), Some("tx_456"));
        assert_eq!(transaction.status, FiatTransactionStatus::Complete);
    }

    #[tokio::test]
    async fn test_update_fiat_transaction_returns_the_status_it_replaced() {
        use FiatTransactionStatus::*;

        let (_, previous) = apply_updates(Some("tx_123".to_string()), vec![status_update(Complete), status_update(Complete)]).await;

        assert_eq!(previous, vec![Pending, Complete]);
    }

    #[tokio::test]
    async fn test_update_fiat_transaction_by_quote_keeps_completed_status() {
        use FiatTransactionStatus::*;

        let by_quote = |status| FiatTransactionUpdate {
            transaction_id: "quote_123".to_string(),
            ..status_update(status)
        };

        let (transaction, previous) = apply_updates(None, vec![by_quote(Complete), by_quote(Pending)]).await;

        assert_eq!(transaction.status, Complete);
        assert_eq!(previous, vec![Pending, Complete]);
    }

    #[tokio::test]
    async fn test_update_fiat_transaction_adds_a_row_for_a_second_provider_id() {
        use FiatTransactionStatus::*;

        let second = FiatTransactionUpdate {
            transaction_id: "quote_123".to_string(),
            provider_transaction_id: Some("tx_456".to_string()),
            ..status_update(Complete)
        };
        let late = FiatTransactionUpdate {
            transaction_id: "tx_456".to_string(),
            ..status_update(Pending)
        };

        let (_, previous) = apply_updates(Some("tx_123".to_string()), vec![second, late]).await;

        assert_eq!(previous, vec![Pending, Complete], "the second update finds the added row, already complete");
    }
}
