use gem_client::{ClientError, ClientExt};
use gem_reqwest::ReqwestClient;
use primitives::FiatProviderName;
use std::collections::HashMap;

use super::mapper::map_sell_quote;
use super::models::{Currencies, CurrencyLimits, MercuryoResponse, Quote, QuoteData, QuoteQuery, QuoteSellQuery, Response, SellLimits};
use super::target::MercuryoTarget;
use crate::error::FiatQuoteError;

pub struct MercuryoClient {
    client: ReqwestClient,
    pub(super) widget_id: String,
    pub(super) secret_key: String,
    pub(super) webhook_secret_key: String,
}

impl MercuryoClient {
    pub const NAME: FiatProviderName = FiatProviderName::Mercuryo;

    pub fn new(client: ReqwestClient, widget_id: String, secret_key: String, webhook_secret_key: String) -> Self {
        MercuryoClient {
            client,
            widget_id,
            secret_key,
            webhook_secret_key,
        }
    }

    pub async fn get_quote_buy(&self, fiat_currency: String, symbol: String, fiat_amount: f64, network: String) -> Result<Quote, Box<dyn std::error::Error + Send + Sync>> {
        let query = QuoteQuery {
            from: fiat_currency.clone(),
            to: symbol.clone(),
            amount: fiat_amount,
            network: network.clone(),
            widget_id: self.widget_id.clone(),
        };
        self.get_quote(MercuryoTarget::BuyRate { query }).await
    }

    pub async fn get_quote_sell(&self, fiat_currency: String, symbol: String, fiat_amount: f64, network: String) -> Result<Quote, Box<dyn std::error::Error + Send + Sync>> {
        let buy_quote = self.get_quote_buy(fiat_currency.clone(), symbol.clone(), fiat_amount, network.clone()).await?;
        let sell_quote = self.get_sell_rate(symbol, fiat_currency, buy_quote.amount, network).await?;

        Ok(map_sell_quote(buy_quote, sell_quote, fiat_amount))
    }

    async fn get_sell_rate(&self, symbol: String, fiat_currency: String, crypto_amount: f64, network: String) -> Result<Quote, Box<dyn std::error::Error + Send + Sync>> {
        let query = QuoteSellQuery {
            from: symbol,
            to: fiat_currency,
            quote_type: "sell".to_string(),
            amount: crypto_amount,
            network,
            widget_id: self.widget_id.clone(),
        };
        self.get_quote(MercuryoTarget::Convert { query }).await
    }

    async fn get_quote(&self, target: MercuryoTarget) -> Result<Quote, Box<dyn std::error::Error + Send + Sync>> {
        let data: Result<QuoteData, _> = self.client.get::<MercuryoResponse<QuoteData>>(target).await?.into();
        match data? {
            QuoteData::Quote(quote) => Ok(quote),
            QuoteData::Empty { currency, fiat_currency } => Err(FiatQuoteError::UnsupportedState(format!("No {fiat_currency} price for {currency}")).into()),
        }
    }

    pub async fn get_currencies(&self) -> Result<Currencies, ClientError> {
        Ok(self.client.get::<Response<Currencies>>(MercuryoTarget::Currencies).await?.data)
    }

    pub async fn get_countries(&self) -> Result<Response<Vec<String>>, ClientError> {
        self.client.get(MercuryoTarget::CardCountries).await
    }

    pub async fn get_buy_limits(&self, from: String, to: String) -> Result<HashMap<String, CurrencyLimits>, ClientError> {
        let target = MercuryoTarget::BuyLimits { from, to, widget_id: self.widget_id.clone() };
        Ok(self.client.get::<Response<HashMap<String, CurrencyLimits>>>(target).await?.data)
    }

    pub async fn get_sell_limits(&self) -> Result<Vec<SellLimits>, ClientError> {
        Ok(self.client.get::<Response<Vec<SellLimits>>>(MercuryoTarget::SellLimits).await?.data)
    }
}
