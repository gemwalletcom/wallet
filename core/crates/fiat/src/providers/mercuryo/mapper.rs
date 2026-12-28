use std::collections::HashMap;

use super::models::{Asset, CurrencyLimits, SellLimits, WebhookData};
use crate::{model::FiatProviderAsset, providers::mercuryo::models::FiatPaymentMethod};
use primitives::{AssetId, Chain, FiatFailureReason, FiatProviderName, FiatTransactionStatus, FiatTransactionUpdate};
use primitives::{PaymentType, currency::Currency, fiat_assets::FiatAssetLimits};
use serde_json::Value;

use super::models::Quote;

pub fn map_sell_quote(buy_quote: Quote, sell_quote: Quote, requested_fiat_amount: f64) -> Quote {
    let fee_ratio = sell_quote.fiat_amount / requested_fiat_amount;
    let adjusted_crypto_amount = buy_quote.amount / fee_ratio;

    Quote {
        amount: adjusted_crypto_amount,
        currency: sell_quote.currency,
        fiat_amount: requested_fiat_amount,
    }
}

pub fn map_asset_chain(chain: String) -> Option<Chain> {
    match chain.as_str() {
        "BITCOIN" => Some(Chain::Bitcoin),
        "ETHEREUM" => Some(Chain::Ethereum),
        "OPTIMISM" => Some(Chain::Optimism),
        "ARBITRUM" => Some(Chain::Arbitrum),
        "BASE" => Some(Chain::Base),
        "TRON" => Some(Chain::Tron),
        "BINANCESMARTCHAIN" => Some(Chain::SmartChain),
        "SOLANA" => Some(Chain::Solana),
        "POLYGON" => Some(Chain::Polygon),
        "COSMOS" => Some(Chain::Cosmos),
        "AVALANCHE" => Some(Chain::AvalancheC),
        "RIPPLE" => Some(Chain::Xrp),
        "LITECOIN" => Some(Chain::Litecoin),
        "FANTOM" => Some(Chain::Fantom),
        "DOGECOIN" => Some(Chain::Doge),
        "DASH" => Some(Chain::Dash),
        "CELESTIA" => Some(Chain::Celestia),
        "NEWTON" => Some(Chain::Ton),
        "NEAR_PROTOCOL" => Some(Chain::Near),
        "LINEA" => Some(Chain::Linea),
        "ZKSYNC" => Some(Chain::ZkSync),
        "INJECTIVE" => Some(Chain::Injective),
        "STELLAR" => Some(Chain::Stellar),
        "ALGORAND" => Some(Chain::Algorand),
        "POLKADOT" => Some(Chain::Polkadot),
        "CARDANO" => Some(Chain::Cardano),
        "BITCOINCASH" => Some(Chain::BitcoinCash),
        "SUI" => Some(Chain::Sui),
        "SONIC" => Some(Chain::Sonic),
        "MONAD" => Some(Chain::Monad),
        "ROBINHOOD" => Some(Chain::Robinhood),
        _ => None,
    }
}

fn map_limits(fiat_payment_methods: &HashMap<String, FiatPaymentMethod>) -> Vec<FiatAssetLimits> {
    fiat_payment_methods
        .iter()
        .filter_map(|(currency_code, fiat_method)| {
            let currency = currency_code.parse::<Currency>().ok()?;
            Some((currency, fiat_method))
        })
        .flat_map(|(currency, fiat_method)| {
            fiat_method
                .payment_methods
                .iter()
                .filter_map(|payment_method| {
                    let payment_type = map_payment_type(&payment_method.code, &payment_method.name)?;
                    Some(FiatAssetLimits {
                        currency: currency.clone(),
                        payment_type,
                        min_amount: Some(fiat_method.limits.min),
                        max_amount: Some(fiat_method.limits.max),
                    })
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

fn map_payment_type(payment_code: &str, payment_name: &str) -> Option<PaymentType> {
    match payment_code {
        "card" if payment_name == "Visa" => Some(PaymentType::Card),
        "google" => Some(PaymentType::GooglePay),
        "apple" => Some(PaymentType::ApplePay),
        _ => None,
    }
}

pub fn map_order_from_webhook(webhook: WebhookData) -> FiatTransactionUpdate {
    let WebhookData {
        merchant_transaction_id,
        transaction_type,
        status,
        fiat_amount,
        fiat_currency,
        tx: transaction,
        ..
    } = webhook;

    let transaction_status = map_status(&transaction_type, &status);

    FiatTransactionUpdate {
        transaction_id: merchant_transaction_id,
        provider_transaction_id: None,
        status: transaction_status,
        transaction_hash: transaction.and_then(|transaction| transaction.id),
        fiat_amount,
        fiat_currency: fiat_currency.map(|currency| currency.to_ascii_uppercase()),
        reason: (transaction_status == FiatTransactionStatus::Failed).then(|| map_failure_reason(&status)),
    }
}

pub fn map_webhook_data(data: Value) -> Result<WebhookData, serde_json::Error> {
    Ok(serde_json::from_value::<super::models::Webhook>(data)?.data)
}

fn map_status(transaction_type: &str, status: &str) -> FiatTransactionStatus {
    match (transaction_type, status) {
        ("withdraw", "completed") | ("sell", "succeeded") => FiatTransactionStatus::Complete,
        (_, "new" | "pending" | "order_scheduled" | "failed_exchange" | "payment_initiated" | "payment_received" | "refund_in_progress" | "paid" | "completed") => FiatTransactionStatus::Pending,
        (_, "cancelled" | "order_failed" | "descriptor_failed" | "failed" | "failed_payout" | "refunded") => FiatTransactionStatus::Failed,
        _ => FiatTransactionStatus::Unknown,
    }
}

fn map_failure_reason(reason: &str) -> FiatFailureReason {
    match reason {
        "cancelled" => FiatFailureReason::Cancelled,
        "descriptor_failed" => FiatFailureReason::VerificationFailed,
        "refunded" => FiatFailureReason::Refunded,
        _ => FiatFailureReason::Other(reason.to_string()),
    }
}

fn map_token_id(asset: &Asset, chain: Option<Chain>) -> Option<String> {
    let contract = (!asset.contract.is_empty()).then_some(asset.contract.clone())?;
    if chain == Some(Chain::Stellar) {
        return Some(AssetId::sub_token_id(&[contract, asset.currency.clone()]));
    }
    Some(contract)
}

pub fn map_asset_with_limits(asset: Asset, buy_limits: Vec<FiatAssetLimits>, sell_limits: Vec<FiatAssetLimits>) -> FiatProviderAsset {
    let chain = map_asset_chain(asset.network.clone());
    let token_id = map_token_id(&asset, chain);
    let buy_limits = if asset.widget_onramp_enabled { buy_limits } else { vec![] };
    let sell_limits = if asset.widget_offramp_enabled { sell_limits } else { vec![] };
    let is_buy_enabled = !buy_limits.is_empty();
    let is_sell_enabled = !sell_limits.is_empty();
    FiatProviderAsset {
        id: asset.clone().currency + "_" + asset.network.as_str(),
        provider: FiatProviderName::Mercuryo,
        chain,
        token_id,
        symbol: asset.clone().currency,
        network: Some(asset.network),
        enabled: is_buy_enabled || is_sell_enabled,
        is_buy_enabled,
        is_sell_enabled,
        unsupported_countries: None,
        buy_limits,
        sell_limits,
    }
}

pub fn map_buy_limits(currency_limits: Option<&CurrencyLimits>, currency: Currency, fiat_payment_methods: &HashMap<String, FiatPaymentMethod>) -> Vec<FiatAssetLimits> {
    match currency_limits {
        Some(limits) => vec![map_card_limits(limits, currency)],
        None => map_limits(fiat_payment_methods),
    }
}

pub fn map_sell_limits(sell_limits: &[SellLimits], asset: &Asset, currency: &Currency) -> Vec<FiatAssetLimits> {
    sell_limits
        .iter()
        .filter(|limits| limits.crypto == asset.currency && limits.network == asset.network && limits.fiat == currency.as_ref())
        .map(|limits| map_card_limits(&limits.fiat_limits, currency.clone()))
        .collect()
}

fn map_card_limits(limits: &CurrencyLimits, currency: Currency) -> FiatAssetLimits {
    FiatAssetLimits {
        currency,
        payment_type: PaymentType::Card,
        min_amount: Some(limits.min),
        max_amount: Some(limits.max),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::mercuryo::models::{Asset, Currencies, Response, Webhook};
    use primitives::asset_constants::ROBINHOOD_USDG_ASSET_ID;
    use primitives::{AssetId, FiatTransactionStatus};

    #[test]
    fn test_map_catalog_assets() {
        let assets: Vec<Asset> = serde_json::from_str(include_str!("../../../testdata/mercuryo/assets_robinhood.json")).unwrap();
        let currencies: Response<Currencies> = serde_json::from_str(include_str!("../../../testdata/mercuryo/assets.json")).unwrap();
        let limits = map_buy_limits(None, Currency::USD, &currencies.data.fiat_payment_methods);
        let expected = [("ETH", AssetId::from_chain(Chain::Robinhood)), ("USDG", ROBINHOOD_USDG_ASSET_ID.clone())];
        assert_eq!(assets.len(), expected.len());
        assert!(!limits.is_empty());

        for (asset, (symbol, asset_id)) in assets.into_iter().zip(expected) {
            let mapped = map_asset_with_limits(asset, limits.clone(), limits.clone());

            assert_eq!(mapped.asset_id(), Some(asset_id));
            assert_eq!(mapped.id, format!("{symbol}_ROBINHOOD"));
            assert_eq!((mapped.symbol.as_str(), mapped.network.as_deref()), (symbol, Some("ROBINHOOD")));
            assert_eq!((mapped.enabled, mapped.is_buy_enabled, mapped.is_sell_enabled), (true, true, true));
            assert_eq!((mapped.buy_limits.len(), mapped.sell_limits.len()), (limits.len(), limits.len()));
        }
    }

    #[test]
    fn test_map_buy_limits() {
        let response: Response<HashMap<String, CurrencyLimits>> = serde_json::from_str(include_str!("../../../testdata/mercuryo/currency_limits_buy.json")).unwrap();

        let limits = map_buy_limits(response.data.get(Currency::USD.as_ref()), Currency::USD, &HashMap::new());

        let limits: Vec<_> = limits.into_iter().map(|x| (x.currency, x.payment_type, x.min_amount, x.max_amount)).collect();
        assert_eq!(limits, vec![(Currency::USD, PaymentType::Card, Some(21.38), Some(16032.34))]);
    }

    #[test]
    fn test_map_sell_limits() {
        let assets: Vec<Asset> = serde_json::from_str(include_str!("../../../testdata/mercuryo/assets_robinhood.json")).unwrap();
        let sell_limits: Response<Vec<SellLimits>> = serde_json::from_str(include_str!("../../../testdata/mercuryo/limits_sell.json")).unwrap();

        for (network, expected) in [("ROBINHOOD", vec![16.04]), ("ETHEREUM", vec![26.73]), ("UNLISTED", vec![])] {
            let asset = Asset {
                network: network.to_string(),
                ..assets[0].clone()
            };

            let minimums: Vec<_> = map_sell_limits(&sell_limits.data, &asset, &Currency::USD).into_iter().filter_map(|x| x.min_amount).collect();

            assert_eq!(minimums, expected, "{network}");
        }
    }

    #[test]
    fn test_map_order_from_webhook_payloads() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let buy: Webhook = serde_json::from_str(include_str!("../../../testdata/mercuryo/webhook_buy_complete.json"))?;
        let mobile_pay: Webhook = serde_json::from_str(include_str!("../../../testdata/mercuryo/webhook_mobile_pay_complete.json"))?;
        let sell: Webhook = serde_json::from_str(include_str!("../../../testdata/mercuryo/webhook_sell_complete.json"))?;
        let deposit: Webhook = serde_json::from_str(include_str!("../../../testdata/mercuryo/webhook_deposit_complete.json"))?;
        let withdraw: Webhook = serde_json::from_str(include_str!("../../../testdata/mercuryo/webhook_withdraw_same_order_complete.json"))?;
        let withdraw_failed: Webhook = serde_json::from_str(include_str!("../../../testdata/mercuryo/webhook_withdraw_failed.json"))?;

        assert_eq!(
            map_order_from_webhook(buy.data),
            FiatTransactionUpdate {
                transaction_id: "11111111-2222-4333-8444-555555555555".to_string(),
                provider_transaction_id: None,
                status: FiatTransactionStatus::Failed,
                transaction_hash: None,
                fiat_amount: Some(270.0),
                fiat_currency: Some("USD".to_string()),
                reason: Some(FiatFailureReason::Cancelled),
            }
        );

        assert_eq!(
            map_order_from_webhook(sell.data),
            FiatTransactionUpdate {
                transaction_id: "bbbbbbbb-cccc-4ddd-8eee-ffffffffffff".to_string(),
                provider_transaction_id: None,
                status: FiatTransactionStatus::Complete,
                transaction_hash: Some("SELL_DEPOSIT_TX_HASH_123".to_string()),
                fiat_amount: Some(250.5),
                fiat_currency: Some("GBP".to_string()),
                reason: None,
            }
        );

        assert_eq!(
            map_order_from_webhook(deposit.data),
            FiatTransactionUpdate {
                transaction_id: "bbbbbbbb-cccc-4ddd-8eee-ffffffffffff".to_string(),
                provider_transaction_id: None,
                status: FiatTransactionStatus::Pending,
                transaction_hash: Some("SELL_DEPOSIT_TX_HASH_123".to_string()),
                fiat_amount: None,
                fiat_currency: None,
                reason: None,
            }
        );

        assert_eq!(
            map_order_from_webhook(mobile_pay.data),
            FiatTransactionUpdate {
                transaction_id: "22222222-3333-4444-8555-666666666666".to_string(),
                provider_transaction_id: None,
                status: FiatTransactionStatus::Pending,
                transaction_hash: None,
                fiat_amount: Some(1500.0),
                fiat_currency: Some("USD".to_string()),
                reason: None,
            }
        );

        assert_eq!(
            map_order_from_webhook(withdraw.data),
            FiatTransactionUpdate {
                transaction_id: "22222222-3333-4444-8555-666666666666".to_string(),
                provider_transaction_id: None,
                status: FiatTransactionStatus::Complete,
                transaction_hash: Some("WITHDRAW_TX_HASH_123".to_string()),
                fiat_amount: Some(1192.13),
                fiat_currency: Some("EUR".to_string()),
                reason: None,
            }
        );

        assert_eq!(
            map_order_from_webhook(withdraw_failed.data),
            FiatTransactionUpdate {
                transaction_id: "22222222-3333-4444-8555-666666666666".to_string(),
                provider_transaction_id: None,
                status: FiatTransactionStatus::Failed,
                transaction_hash: None,
                fiat_amount: Some(1500.0),
                fiat_currency: Some("USD".to_string()),
                reason: Some(FiatFailureReason::Other("failed".to_string())),
            }
        );

        Ok(())
    }

    #[test]
    fn test_map_status() {
        for (transaction_type, statuses) in [
            ("buy", ["new", "pending", "order_scheduled", "failed_exchange", "payment_initiated", "payment_received", "paid", "completed"].as_slice()),
            ("buy_acquirer", &["refund_in_progress", "payment_received"]),
            ("withdraw", &["new", "pending", "order_scheduled"]),
            ("deposit", &["new", "pending", "completed"]),
            ("sell", &["new", "pending", "completed"]),
        ] {
            for status in statuses {
                assert_eq!(map_status(transaction_type, status), FiatTransactionStatus::Pending, "{transaction_type} {status}");
            }
        }
        for (transaction_type, status) in [
            ("buy", "cancelled"),
            ("buy", "order_failed"),
            ("buy", "descriptor_failed"),
            ("buy_acquirer", "refunded"),
            ("withdraw", "failed"),
            ("deposit", "failed"),
            ("sell", "failed"),
            ("sell", "failed_payout"),
        ] {
            assert_eq!(map_status(transaction_type, status), FiatTransactionStatus::Failed, "{transaction_type} {status}");
        }
        assert_eq!(map_status("withdraw", "completed"), FiatTransactionStatus::Complete);
        assert_eq!(map_status("sell", "succeeded"), FiatTransactionStatus::Complete);
        assert_eq!(map_status("sell", "unexpected"), FiatTransactionStatus::Unknown);
    }

    #[test]
    fn test_map_webhook_data_extracts_payload() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let payload = map_webhook_data(serde_json::from_str(include_str!("../../../testdata/mercuryo/webhook_buy_complete.json"))?).unwrap();

        assert_eq!(payload.id, "buy_provider_tx_123456789");
        assert_eq!(payload.status, "cancelled");
        assert_eq!(payload.fiat_currency.as_deref(), Some("USD"));
        Ok(())
    }

    #[test]
    fn test_map_trump_asset() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let currencies = serde_json::from_str::<Response<Currencies>>(include_str!("../../../testdata/mercuryo/assets.json"))?.data;

        let trump_asset = currencies.config.crypto_currencies.iter().find(|asset| asset.currency == "TRUMP" && asset.network == "SOLANA").unwrap();

        let result = map_asset_with_limits(trump_asset.clone(), vec![], vec![]);

        assert_eq!(result.symbol, "TRUMP");
        assert_eq!(result.chain, Some(Chain::Solana));
        assert_eq!(result.token_id, Some("6p6xgHyF7AeE6TZkSmFsko444wqoP15icUSqi2jfGiPN".to_string()));
        assert_eq!(result.network, Some("SOLANA".to_string()));
        assert_eq!(result.id, "TRUMP_SOLANA");

        Ok(())
    }

    #[test]
    fn test_map_asset_availability() {
        let currencies = serde_json::from_str::<Response<Currencies>>(include_str!("../../../testdata/mercuryo/assets.json")).unwrap().data;
        let limits = map_buy_limits(None, Currency::USD, &currencies.fiat_payment_methods);
        assert!(!limits.is_empty());

        for (buy, sell) in [(false, false), (false, true), (true, false), (true, true)] {
            let mut asset = currencies.config.crypto_currencies[0].clone();
            asset.widget_onramp_enabled = buy;
            asset.widget_offramp_enabled = sell;
            let mapped = map_asset_with_limits(asset, limits.clone(), limits.clone());
            assert_eq!((mapped.enabled, mapped.is_buy_enabled, mapped.is_sell_enabled), (buy || sell, buy, sell));
            assert_eq!(mapped.buy_limits.len(), if buy { limits.len() } else { 0 });
            assert_eq!(mapped.sell_limits.len(), if sell { limits.len() } else { 0 });
        }
    }

    #[test]
    fn test_map_stellar_asset_id() {
        let result = map_asset_with_limits(
            Asset {
                currency: "USDC".to_string(),
                widget_onramp_enabled: true,
                widget_offramp_enabled: true,
                network: "STELLAR".to_string(),
                contract: "GA5ZSEJYB37JRC5AVCIA5MOP4RHTM335X2KGX3IHOJAPP5RE34K4KZVN".to_string(),
            },
            vec![],
            vec![],
        );

        assert_eq!(result.chain, Some(Chain::Stellar));
        assert_eq!(result.token_id, Some("GA5ZSEJYB37JRC5AVCIA5MOP4RHTM335X2KGX3IHOJAPP5RE34K4KZVN::USDC".to_string()));
        assert_eq!(result.asset_id(), Some(AssetId::from_token(Chain::Stellar, "GA5ZSEJYB37JRC5AVCIA5MOP4RHTM335X2KGX3IHOJAPP5RE34K4KZVN::USDC")));
    }

    #[test]
    fn test_contract_assets_mapping() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let currencies = serde_json::from_str::<Response<Currencies>>(include_str!("../../../testdata/mercuryo/assets.json"))?.data;

        let all_assets: Vec<_> = currencies.config.crypto_currencies.into_iter().map(|asset| map_asset_with_limits(asset, vec![], vec![])).collect();

        let contract_assets: Vec<_> = all_assets.iter().filter(|asset| asset.token_id.is_some()).collect();

        let trump_assets: Vec<_> = all_assets.iter().filter(|asset| asset.symbol == "TRUMP").collect();

        println!("Total assets: {}", all_assets.len());
        println!("Contract-based assets: {}", contract_assets.len());
        println!("TRUMP assets: {}", trump_assets.len());

        for trump in &trump_assets {
            println!("TRUMP asset: {} on {:?} with contract: {:?}", trump.id, trump.chain, trump.token_id);
            println!("TRUMP asset_id(): {:?}", trump.asset_id());
        }

        assert!(!contract_assets.is_empty());
        assert!(!trump_assets.is_empty());

        Ok(())
    }

    #[test]
    fn test_map_sell_quote() {
        let buy_quote = Quote {
            amount: 0.031198,
            currency: "ETH".to_string(),
            fiat_amount: 100.0,
        };
        let sell_quote = Quote {
            amount: 0.031198,
            currency: "ETH".to_string(),
            fiat_amount: 90.26,
        };

        let result = map_sell_quote(buy_quote, sell_quote, 100.0);

        assert!((result.amount - 0.03456).abs() < 0.0001);
        assert_eq!(result.fiat_amount, 100.0);
        assert_eq!(result.currency, "ETH");
    }
}
