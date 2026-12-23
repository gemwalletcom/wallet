use crate::FiatQuoteRequest;
use crate::{
    FiatProvider, FiatWebhookRequest,
    error::FiatQuoteError,
    model::{FiatMapping, FiatProviderAsset},
    provider::generate_quote_id,
    providers::mercuryo::mapper::{map_asset_limits, map_asset_with_limits},
};
use async_trait::async_trait;
use futures::future;
use primitives::currency::Currency;
use primitives::fiat_assets::FiatAssetLimits;
use primitives::{FiatProviderCountry, FiatProviderName, FiatQuoteResponse, FiatQuoteType, FiatQuoteUrl, FiatQuoteUrlData, FiatWebhook};
use std::collections::HashMap;
use std::error::Error;

use super::{
    client::MercuryoClient,
    mapper::{map_order_from_webhook, map_webhook_data},
    models::FiatPaymentMethod,
    widget::MercuryoWidget,
};

impl MercuryoClient {
    async fn get_asset_limits(&self, symbol: &str, currency: &Currency, quote_type: FiatQuoteType, is_enabled: bool, fiat_payment_methods: &HashMap<String, FiatPaymentMethod>) -> Vec<FiatAssetLimits> {
        if !is_enabled {
            return vec![];
        }
        match self.get_currency_limits(symbol.to_string(), currency.as_ref().to_string(), quote_type).await {
            Ok(response) => map_asset_limits(response.data.get(currency.as_ref()), currency.clone(), fiat_payment_methods),
            Err(_) => map_asset_limits(None, currency.clone(), fiat_payment_methods),
        }
    }
}

#[async_trait]
impl FiatProvider for MercuryoClient {
    fn name(&self) -> FiatProviderName {
        Self::NAME
    }

    async fn get_assets(&self) -> Result<Vec<FiatProviderAsset>, Box<dyn std::error::Error + Send + Sync>> {
        let currencies = self.get_currencies().await?;
        let currency = &Currency::USD;
        let fiat_payment_methods = &currencies.fiat_payment_methods;

        let assets = future::join_all(currencies.config.crypto_currencies.into_iter().map(|asset| async move {
            let (buy_limits, sell_limits) = future::join(
                self.get_asset_limits(&asset.currency, currency, FiatQuoteType::Buy, asset.widget_onramp_enabled, fiat_payment_methods),
                self.get_asset_limits(&asset.currency, currency, FiatQuoteType::Sell, asset.widget_offramp_enabled, fiat_payment_methods),
            )
            .await;
            map_asset_with_limits(asset, buy_limits, sell_limits)
        }))
        .await;

        Ok(assets)
    }

    async fn get_countries(&self) -> Result<Vec<FiatProviderCountry>, Box<dyn std::error::Error + Send + Sync>> {
        Ok(self
            .get_countries()
            .await?
            .data
            .into_iter()
            .map(|x| FiatProviderCountry {
                provider: Self::NAME,
                alpha2: x.to_uppercase(),
                is_allowed: true,
            })
            .collect())
    }

    async fn parse_webhook(&self, request: FiatWebhookRequest) -> Result<FiatWebhook, Box<dyn std::error::Error + Send + Sync>> {
        self.verify_webhook(&request)?;
        let webhook_data = map_webhook_data(request.data).map_err(|_| FiatQuoteError::InvalidWebhook)?;
        Ok(FiatWebhook::Transaction(map_order_from_webhook(webhook_data)))
    }

    async fn get_quote_buy(&self, request: FiatQuoteRequest, request_map: FiatMapping) -> Result<FiatQuoteResponse, Box<dyn Error + Send + Sync>> {
        let network = request_map.asset_symbol.network.clone().unwrap_or_default();
        let merchant_transaction_id = generate_quote_id();
        let quote = self.get_quote_buy(request.currency.clone(), request_map.asset_symbol.symbol, request.amount, network).await?;

        Ok(FiatQuoteResponse::new(merchant_transaction_id, request.amount, quote.amount))
    }

    async fn get_quote_sell(&self, request: FiatQuoteRequest, request_map: FiatMapping) -> Result<FiatQuoteResponse, Box<dyn Error + Send + Sync>> {
        let network = request_map.asset_symbol.network.clone().unwrap_or_default();
        let merchant_transaction_id = generate_quote_id();
        let quote = self.get_quote_sell(request.currency.clone(), request_map.asset_symbol.symbol, request.amount, network).await?;

        Ok(FiatQuoteResponse::new(merchant_transaction_id, request.amount, quote.amount))
    }

    async fn get_quote_url(&self, data: FiatQuoteUrlData) -> Result<FiatQuoteUrl, Box<dyn Error + Send + Sync>> {
        let network = data.asset_symbol.network.unwrap_or_default();
        let amount = match data.quote.quote_type {
            FiatQuoteType::Buy => data.quote.fiat_amount,
            FiatQuoteType::Sell => data.quote.crypto_amount,
        };

        let widget = MercuryoWidget::new(
            self.widget_id.clone(),
            self.secret_key.clone(),
            data.quote.id.clone(),
            data.wallet_address,
            data.ip_address,
            data.asset_symbol.symbol,
            amount,
            data.quote.quote_type,
            network,
        );

        Ok(FiatQuoteUrl {
            redirect_url: widget.to_url(),
            provider_transaction_id: None,
        })
    }
}

#[cfg(all(test, feature = "fiat_integration_tests"))]
mod fiat_integration_tests {
    use crate::FiatQuoteRequest;
    use crate::testkit::*;
    use crate::{FiatProvider, model::FiatMapping};
    use primitives::FiatProviderName;

    #[tokio::test]
    async fn test_mercuryo_get_buy_quote() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_mercuryo_test_client();

        let request = FiatQuoteRequest::mock();
        let mapping = FiatMapping::mock();

        let quote = FiatProvider::get_quote_buy(&client, request.clone(), mapping).await?;

        println!("Mercuryo buy quote: {:?}", quote);
        assert!(!quote.quote_id.is_empty());
        assert!(quote.crypto_amount > 0.0);
        assert_eq!(quote.fiat_amount, request.amount);

        Ok(())
    }

    #[tokio::test]
    async fn test_mercuryo_get_assets() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_mercuryo_test_client();
        let assets = FiatProvider::get_assets(&client).await?;

        assert!(!assets.is_empty());

        let assets_with_limits = assets.iter().filter(|a| !a.buy_limits.is_empty()).count();
        assert!(assets_with_limits > 0);

        if let Some(asset) = assets.iter().find(|a| !a.buy_limits.is_empty()) {
            assert_eq!(asset.buy_limits.len(), asset.sell_limits.len());
            assert!(asset.buy_limits[0].min_amount.is_some() || asset.buy_limits[0].max_amount.is_some());
        }

        Ok(())
    }

    #[tokio::test]
    async fn test_mercuryo_get_countries() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_mercuryo_test_client();
        let countries = FiatProvider::get_countries(&client).await?;

        assert!(!countries.is_empty());
        println!("Found {} Mercuryo countries", countries.len());

        if let Some(country) = countries.first() {
            assert_eq!(country.provider, FiatProviderName::Mercuryo);
            assert!(!country.alpha2.is_empty());
            println!("Sample Mercuryo country: {:?}", country);
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::{FiatProvider, FiatWebhookRequest, providers::mercuryo::client::MercuryoClient};
    use primitives::{FiatTransactionError, FiatTransactionStatus, FiatTransactionUpdate, FiatWebhook};

    fn assert_transaction(webhook: FiatWebhook, expected: FiatTransactionUpdate) {
        match webhook {
            FiatWebhook::Transaction(transaction) => assert_eq!(transaction, expected),
            webhook => panic!("unexpected webhook: {webhook:?}"),
        }
    }

    #[tokio::test]
    async fn test_parse_webhook_accepts_signed_transaction() {
        let raw_body = include_str!("../../../testdata/mercuryo/webhook_buy_complete.json");

        let result = MercuryoClient::mock().parse_webhook(FiatWebhookRequest::mock_mercuryo_signed(raw_body)).await.unwrap();

        assert_transaction(
            result,
            FiatTransactionUpdate {
                transaction_id: "11111111-2222-4333-8444-555555555555".to_string(),
                provider_transaction_id: None,
                status: FiatTransactionStatus::Failed,
                transaction_hash: None,
                fiat_amount: Some(270.0),
                fiat_currency: Some("USD".to_string()),
                error: Some(FiatTransactionError::Cancelled),
            },
        );
    }

    #[tokio::test]
    async fn test_parse_webhook_rejects_missing_signature() {
        let raw_body = include_str!("../../../testdata/mercuryo/webhook_buy_complete.json");
        let request = FiatWebhookRequest::mock(raw_body);

        assert!(MercuryoClient::mock().parse_webhook(request).await.is_err());
    }
}
