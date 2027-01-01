use std::collections::HashSet;
use std::error::Error;
use std::sync::Arc;

use cacher::{CachedFiatQuote, FiatQuoteCacher, RateLimitCacher};
use config_keys::{ConfigKey, RateLimitKey};
use fiat::FiatQuoteRequest;
use fiat::error::FiatQuoteError;
use fiat::model::{FiatMapping, FiatMappingMap};
use fiat::quotes::{compare_quotes, get_provider_quote, is_country_allowed, is_provider_eligible};
use fiat::{FiatDeviceContext, FiatProvider, FiatWebhookRequest, IpAddressProvider};
use futures::future::join_all;
use gem_tracing::{error_with_fields, info_with_fields};
use gem_wallet_auth::verify_auth_signature;
use primitives::{
    Asset, AssetId, AuthMessage, Chain, DeviceLocale, FiatAsset, FiatAssetSymbol, FiatAssets, FiatQuote, FiatQuoteError as ProviderQuoteError, FiatQuoteType, FiatQuoteUrl, FiatQuoteUrlData, FiatQuoteUrlRequest, FiatQuotes, FiatTransaction,
    FiatTransactionData, FiatWebhook, RequestError,
};
use storage::{DatabaseError, WalletAddress};
use streamer::{FiatWebhookPayload, StreamProducerQueue};

use super::error::FiatServiceError;
use super::repository::{QuoteContext, Repository};
use crate::ConfigCacher;
use crate::app::client_country;
use crate::assets::AssetCatalogClient;

pub struct FiatClient {
    repository: Arc<dyn Repository>,
    config: Arc<ConfigCacher>,
    quote_cacher: Arc<dyn FiatQuoteCacher>,
    rate_limiter: Arc<dyn RateLimitCacher>,
    providers: Vec<Box<dyn FiatProvider + Send + Sync>>,
    ip_address_provider: Arc<dyn IpAddressProvider>,
    stream_producer: Arc<dyn StreamProducerQueue>,
    asset_catalog: Arc<AssetCatalogClient>,
}

impl FiatClient {
    pub(crate) fn new(
        repository: Arc<dyn Repository>,
        config: Arc<ConfigCacher>,
        quote_cacher: Arc<dyn FiatQuoteCacher>,
        rate_limiter: Arc<dyn RateLimitCacher>,
        providers: Vec<Box<dyn FiatProvider + Send + Sync>>,
        ip_address_provider: Arc<dyn IpAddressProvider>,
        stream_producer: Arc<dyn StreamProducerQueue>,
        asset_catalog: Arc<AssetCatalogClient>,
    ) -> Self {
        Self {
            repository,
            config,
            quote_cacher,
            rate_limiter,
            providers,
            ip_address_provider,
            stream_producer,
            asset_catalog,
        }
    }

    pub async fn get_on_ramp_assets(&self) -> Result<FiatAssets, Box<dyn Error + Send + Sync>> {
        Ok(self.asset_catalog.get().await?.fiat_on_ramp_assets)
    }

    pub async fn get_off_ramp_assets(&self) -> Result<FiatAssets, Box<dyn Error + Send + Sync>> {
        Ok(self.asset_catalog.get().await?.fiat_off_ramp_assets)
    }

    pub async fn get_quote_assets(&self, quote_type: FiatQuoteType) -> Result<FiatAssets, Box<dyn Error + Send + Sync>> {
        match quote_type {
            FiatQuoteType::Buy => self.get_on_ramp_assets().await,
            FiatQuoteType::Sell => self.get_off_ramp_assets().await,
        }
    }

    pub async fn get_transactions_by_device_wallet_id(&self, device_row_id: i32, wallet_id: i32) -> Result<Vec<FiatTransactionData>, Box<dyn Error + Send + Sync>> {
        let transactions = self.repository.get_wallet_fiat_transactions(device_row_id, wallet_id).await?;
        let pending_timeout = self.config.get_duration(ConfigKey::FiatTransactionPendingTimeout).await?;
        Ok(transactions.into_iter().map(|transaction| fiat::fiat_transaction_info(transaction, pending_timeout)).collect())
    }

    pub async fn get_transactions_by_device_id(&self, device_id: &str) -> Result<Vec<FiatTransactionData>, Box<dyn Error + Send + Sync>> {
        let transactions = self.repository.get_device_fiat_transactions(device_id.to_string()).await?;
        let pending_timeout = self.config.get_duration(ConfigKey::FiatTransactionPendingTimeout).await?;
        Ok(transactions.into_iter().map(|transaction| fiat::fiat_transaction_info(transaction, pending_timeout)).collect())
    }

    pub async fn publish_webhook(&self, request: FiatWebhookRequest, provider_name: &str) -> Result<FiatWebhookPayload, FiatServiceError> {
        let provider = self.provider(provider_name)?;
        let name = provider.name();
        let provider_id = name.as_ref();
        let webhook_data = request.data.clone();
        let webhook = provider.parse_webhook(request).await.map_err(|error| {
            let error = FiatServiceError::provider(error);
            if matches!(error, FiatServiceError::Quote(FiatQuoteError::InvalidWebhook)) {
                error_with_fields!("invalid fiat webhook payload", &error, provider = provider_id, payload = format!("{webhook_data:#}"));
            } else {
                error_with_fields!("rejected fiat webhook", &error, provider = provider_id);
            }
            error
        })?;

        let (kind, transaction_id) = match &webhook {
            FiatWebhook::OrderId(order_id) => ("order_id", Some(order_id.clone())),
            FiatWebhook::Transaction(transaction) => ("transaction", transaction.provider_transaction_id.clone().or_else(|| Some(transaction.transaction_id.clone()))),
            FiatWebhook::None => ("none", None),
        };
        let transaction_id = transaction_id.unwrap_or_default();

        info_with_fields!("received fiat webhook", provider = provider_id, kind = kind, transaction_id = transaction_id.as_str());

        let payload = FiatWebhookPayload::new(name, webhook_data, webhook);
        match payload.payload {
            FiatWebhook::OrderId(_) | FiatWebhook::Transaction(_) => {
                self.stream_producer.publish_fiat_webhook(payload.clone()).await?;
                info_with_fields!("published fiat webhook", provider = provider_id, transaction_id = transaction_id.as_str());
            }
            FiatWebhook::None => {
                info_with_fields!("ignored fiat webhook", provider = provider_id);
            }
        }
        Ok(payload)
    }

    pub async fn get_quotes(&self, request: FiatQuoteRequest) -> Result<FiatQuotes, FiatServiceError> {
        let asset = self.get_asset(&request.asset_id).await?;
        let country = self.country(&request.ip_address, None).await?;
        let (quotes, errors) = self.get_provider_quotes(&request, &asset, &country).await?;
        Ok(FiatQuotes {
            quotes: quotes.into_iter().map(|quote| quote.quote).collect(),
            errors,
        })
    }

    pub async fn get_device_quotes(&self, request: FiatQuoteRequest, context: &FiatDeviceContext) -> Result<FiatQuotes, FiatServiceError> {
        context.validate_wallet()?;
        self.consume_limits(context, RateLimitKey::FiatQuoteRequestPerDeviceLimit, RateLimitKey::FiatQuoteRequestPerIpLimit).await?;
        let asset = self.get_asset(&request.asset_id).await?;
        if self.config.get_bool(ConfigKey::FiatValidateSubscription).await? {
            self.subscription_address(context, asset.chain()).await?;
        }
        let country = self.country(&context.ip_address, context.country.as_deref()).await?;
        let (quotes, errors) = self.get_provider_quotes(&request, &asset, &country).await?;
        Ok(FiatQuotes {
            quotes: self.add_quotes(context, quotes).await?,
            errors,
        })
    }

    pub async fn get_quote_url(&self, quote_id: &str, context: &FiatDeviceContext, locale: DeviceLocale) -> Result<FiatQuoteUrl, FiatServiceError> {
        let (quote, wallet_address) = self.quote_with_address(quote_id, context).await?;
        self.quote_url(quote_id, context, locale, quote, wallet_address).await
    }

    pub async fn get_signed_quote_url(&self, request: &FiatQuoteUrlRequest, context: &FiatDeviceContext, locale: DeviceLocale) -> Result<FiatQuoteUrl, FiatServiceError> {
        let (quote, wallet_address) = self.quote_with_address(&request.quote_id, context).await?;
        let message = AuthMessage {
            chain: quote.quote.asset.chain(),
            address: wallet_address.address.clone(),
            auth_nonce: request.quote_id.clone(),
        };
        if !verify_auth_signature(&message, &request.signature) {
            info_with_fields!("fiat quote url refused", provider = quote.quote.provider.id.as_ref(), chain = message.chain.as_ref(), quote_id = request.quote_id.as_str());
            return Err(RequestError::Forbidden.into());
        }
        self.quote_url(&request.quote_id, context, locale, quote, wallet_address).await
    }

    fn provider(&self, provider_name: &str) -> Result<&(dyn FiatProvider + Send + Sync), FiatServiceError> {
        self.providers
            .iter()
            .find(|provider| provider.name().as_ref() == provider_name)
            .map(AsRef::as_ref)
            .ok_or_else(|| FiatServiceError::Internal(format!("Provider {provider_name} not found").into()))
    }

    async fn country(&self, ip_address: &str, country: Option<&str>) -> Result<String, FiatServiceError> {
        client_country(self.ip_address_provider.as_ref(), ip_address, country)
            .await
            .map_err(|error| FiatServiceError::Internal(format!("IP address validation failed: {error}").into()))
    }

    async fn get_provider_quotes(&self, request: &FiatQuoteRequest, asset: &Asset, country_code: &str) -> Result<(Vec<CachedFiatQuote>, Vec<ProviderQuoteError>), FiatServiceError> {
        let QuoteContext {
            countries: providers_countries,
            fiat_assets,
            providers: db_providers,
        } = self.repository.get_quote_context(asset.id.clone(), country_code).await?;
        let quote_timeout = self.config.get_duration(ConfigKey::FiatQuoteTimeout).await?;
        let fiat_mapping_map = fiat_mapping(asset, request.quote_type, fiat_assets);
        if !is_country_allowed(&providers_countries, country_code, request.provider_id.as_deref()) {
            return Err(FiatQuoteError::RegionUnavailable.into());
        }

        let requests = self.providers.iter().filter(|provider| request.provider_id.as_deref().is_none_or(|id| provider.name().as_ref() == id)).filter_map(|provider| {
            let provider_name = provider.name();
            let db_provider = db_providers.iter().find(|db_provider| db_provider.id == provider_name)?;
            let countries: HashSet<String> = providers_countries
                .iter()
                .filter(|country| country.provider == provider_name && country.is_allowed)
                .map(|country| country.alpha2.clone())
                .collect();
            let mapping = fiat_mapping_map.get(provider_name.as_ref());
            if !is_provider_eligible(db_provider, &countries, mapping, country_code, request) {
                return None;
            }
            let mapping = mapping?;
            Some(async move {
                get_provider_quote(provider.as_ref(), request, asset, mapping, &db_provider.payment_methods, quote_timeout)
                    .await
                    .map(|quote| CachedFiatQuote {
                        quote,
                        asset_symbol: mapping.asset_symbol.clone(),
                        country_code: Some(country_code.to_string()),
                        url: None,
                    })
                    .map_err(|error| {
                        info_with_fields!(
                            "fiat quote failed",
                            provider = provider_name.as_ref(),
                            transaction_type = request.quote_type.as_ref(),
                            chain = asset.id.chain.as_ref(),
                            error = error.to_string()
                        );
                        ProviderQuoteError::new(Some(provider_name.as_ref().to_string()), error.to_string())
                    })
            })
        });

        let mut quotes = Vec::new();
        let mut errors = Vec::new();
        for result in join_all(requests).await {
            match result {
                Ok(quote) => quotes.push(quote),
                Err(error) => errors.push(error),
            }
        }
        quotes.sort_by(|a, b| compare_quotes(request.quote_type, &a.quote, &b.quote, &db_providers));

        Ok((quotes, errors))
    }

    async fn quote_with_address(&self, quote_id: &str, context: &FiatDeviceContext) -> Result<(CachedFiatQuote, WalletAddress), FiatServiceError> {
        context.validate_wallet()?;
        self.consume_limits(context, RateLimitKey::FiatQuoteUrlRequestPerDeviceLimit, RateLimitKey::FiatQuoteUrlRequestPerIpLimit).await?;
        let quote = self.quote(context, quote_id).await?;
        let wallet_address = self.subscription_address(context, quote.quote.asset.chain()).await?;
        Ok((quote, wallet_address))
    }

    async fn quote_url(&self, quote_id: &str, context: &FiatDeviceContext, locale: DeviceLocale, quote: CachedFiatQuote, wallet_address: WalletAddress) -> Result<FiatQuoteUrl, FiatServiceError> {
        if let Some(url) = quote.url {
            return Ok(url);
        }
        let CachedFiatQuote { quote, asset_symbol, country_code, .. } = quote;
        let provider = self.provider(quote.provider.id.as_ref())?;
        let country_code = match country_code {
            Some(country_code) => country_code,
            None => self.country(&context.ip_address, context.country.as_deref()).await?,
        };
        let data = FiatQuoteUrlData {
            quote,
            asset_symbol,
            wallet_address: wallet_address.address,
            ip_address: context.ip_address.clone(),
            country_code,
            locale,
        };

        let url = provider.get_quote_url(data.clone()).await.map_err(|error| {
            info_with_fields!(
                "fiat quote url failed",
                provider = data.quote.provider.id.as_ref(),
                transaction_type = data.quote.quote_type.as_ref(),
                chain = data.quote.asset.id.chain.as_ref(),
                quote_id = quote_id,
                error = error.to_string()
            );
            FiatServiceError::provider(error)
        })?;
        let pending_transaction = FiatTransaction::new_pending(&data, url.provider_transaction_id.clone());
        self.repository.add_fiat_transaction(pending_transaction, context.device_id, context.wallet_id, wallet_address.id).await?;
        let quote = CachedFiatQuote {
            url: Some(url.clone()),
            ..self.quote(context, quote_id).await?
        };
        self.quote_cacher.set_quotes(context.device_id, context.wallet_id, &[(quote_id.to_string(), quote)]).await?;
        info_with_fields!("fiat quote url created", provider = data.quote.provider.id.as_ref(), quote_id = quote_id);

        Ok(url)
    }

    async fn add_quotes(&self, context: &FiatDeviceContext, quotes: Vec<CachedFiatQuote>) -> Result<Vec<FiatQuote>, FiatServiceError> {
        let scoped_quotes: Vec<_> = quotes.into_iter().map(|quote| (gem_uuid::v4(), quote)).collect();
        self.quote_cacher.set_quotes(context.device_id, context.wallet_id, &scoped_quotes).await?;
        Ok(scoped_quotes.into_iter().map(|(quote_id, quote)| FiatQuote { id: quote_id, ..quote.quote }).collect())
    }

    async fn quote(&self, context: &FiatDeviceContext, quote_id: &str) -> Result<CachedFiatQuote, FiatServiceError> {
        match self.quote_cacher.quote(context.device_id, context.wallet_id, quote_id).await? {
            Some(quote) => Ok(quote),
            None => Err(RequestError::Forbidden.into()),
        }
    }

    async fn get_asset(&self, asset_id: &AssetId) -> Result<Asset, DatabaseError> {
        self.repository.get_asset(asset_id.clone()).await
    }

    async fn subscription_address(&self, context: &FiatDeviceContext, chain: Chain) -> Result<WalletAddress, FiatServiceError> {
        match self.repository.get_subscription_address(context.device_id, context.wallet_id, chain).await {
            Ok(address) => Ok(address),
            Err(error) if error.is_not_found() => Err(RequestError::Forbidden.into()),
            Err(error) => Err(error.into()),
        }
    }

    async fn consume_limits(&self, context: &FiatDeviceContext, device_key: RateLimitKey, ip_key: RateLimitKey) -> Result<(), FiatServiceError> {
        let device_id = context.device_id.to_string();
        let mut allowed = true;
        for (key, scope) in [(device_key, device_id.as_str()), (ip_key, context.ip_address.as_str())] {
            allowed &= self.rate_limiter.consume(key, scope, self.config.get_rate_limit(key).await?).await?;
        }
        if !allowed {
            return Err(RequestError::LimitReached.into());
        }
        Ok(())
    }
}

fn fiat_mapping(asset: &Asset, quote_type: FiatQuoteType, fiat_assets: Vec<FiatAsset>) -> FiatMappingMap {
    fiat_assets
        .into_iter()
        .filter(|fiat_asset| match quote_type {
            FiatQuoteType::Buy => fiat_asset.is_buy_enabled,
            FiatQuoteType::Sell => fiat_asset.is_sell_enabled,
        })
        .map(|fiat_asset| {
            (
                fiat_asset.provider.as_ref().to_string(),
                FiatMapping {
                    asset: asset.clone(),
                    asset_symbol: FiatAssetSymbol {
                        symbol: fiat_asset.symbol,
                        network: fiat_asset.network,
                    },
                    unsupported_countries: fiat_asset.unsupported_countries,
                    buy_limits: fiat_asset.buy_limits,
                    sell_limits: fiat_asset.sell_limits,
                },
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use gem_wallet_auth::sign_auth_message;
    use primitives::FiatProviderName;
    use primitives::testkit::signer_mock::{TEST_PRIVATE_KEY, TEST_PRIVATE_KEY_ETHEREUM_ADDRESS};

    use super::*;
    use crate::testkit::{CountingIpAddressProvider, MemoryAssetCatalogCacher, MemoryAssetRepository, MemoryConfigRepository, MemoryFiatQuoteCacher, MemoryFiatRepository, MemoryRateLimiter, RecordingStreamProducer};

    #[tokio::test]
    async fn test_get_signed_quote_url() {
        let config = Arc::new(ConfigCacher::new(Arc::new(MemoryConfigRepository::new())));
        let quotes = Arc::new(MemoryFiatQuoteCacher::default());
        let client = FiatClient::new(
            Arc::new(MemoryFiatRepository::default().with_address(Chain::Ethereum, TEST_PRIVATE_KEY_ETHEREUM_ADDRESS)),
            config.clone(),
            quotes.clone(),
            Arc::new(MemoryRateLimiter::default()),
            vec![],
            Arc::new(CountingIpAddressProvider::default()),
            Arc::new(RecordingStreamProducer::new()),
            Arc::new(AssetCatalogClient::new(Arc::new(MemoryAssetRepository::new(vec![])), Arc::new(MemoryAssetCatalogCacher::default()), config)),
        );
        let context = FiatDeviceContext::mock();
        let quote = CachedFiatQuote {
            quote: FiatQuote {
                asset: Asset::from_chain(Chain::Ethereum),
                ..FiatQuote::mock(FiatProviderName::MoonPay)
            },
            asset_symbol: FiatAssetSymbol { symbol: "ETH".to_string(), network: None },
            country_code: None,
            url: Some(FiatQuoteUrl {
                redirect_url: "https://provider.example/checkout".to_string(),
                provider_transaction_id: None,
            }),
        };
        quotes.set_quotes(context.device_id, context.wallet_id, &[("quote-1".to_string(), quote)]).await.unwrap();
        let refused = Err(RequestError::Forbidden.to_string());

        for (chain, address, auth_nonce, expected) in [
            (Chain::Ethereum, TEST_PRIVATE_KEY_ETHEREUM_ADDRESS, "quote-1", Ok("https://provider.example/checkout".to_string())),
            (Chain::Ethereum, TEST_PRIVATE_KEY_ETHEREUM_ADDRESS, "quote-2", refused.clone()),
            (Chain::SmartChain, TEST_PRIVATE_KEY_ETHEREUM_ADDRESS, "quote-1", refused.clone()),
            (Chain::Ethereum, "", "quote-1", refused),
        ] {
            let message = AuthMessage {
                auth_nonce: auth_nonce.to_string(),
                ..AuthMessage::mock(chain, address)
            };
            let request = FiatQuoteUrlRequest {
                quote_id: "quote-1".to_string(),
                signature: sign_auth_message(&message, &TEST_PRIVATE_KEY).unwrap(),
            };
            let url = client.get_signed_quote_url(&request, &context, DeviceLocale::EN).await;
            assert_eq!(url.map(|url| url.redirect_url).map_err(|error| error.to_string()), expected, "{chain} {address} {auth_nonce}");
        }
    }
}
