use crate::provider::DEFAULT_PAYMENT_METHODS;
use crate::providers::moonpay::models::{Asset, FiatCurrencyType, Transaction, WebhookEvent, WebhookPayload};
use primitives::currency::Currency;
use primitives::fiat_assets::FiatAssetLimits;
use primitives::{Chain, FiatFailureReason, FiatQuoteType, FiatTransactionStatus, FiatTransactionUpdate, FiatWebhook};

#[cfg(test)]
use primitives::PaymentType;

pub fn map_webhook(data: serde_json::Value) -> Result<FiatWebhook, serde_json::Error> {
    Ok(match serde_json::from_value::<WebhookPayload>(data)? {
        WebhookPayload::Wrapped(payload) => FiatWebhook::Transaction(map_order(payload.data)),
        WebhookPayload::Bare(payload) => FiatWebhook::Transaction(map_order(payload)),
        WebhookPayload::Event(WebhookEvent::TransactionAbandoned) => FiatWebhook::None,
    })
}

pub fn map_limits(fiat_currencies: &[Asset], quote_type: FiatQuoteType) -> Vec<FiatAssetLimits> {
    fiat_currencies
        .iter()
        .filter(|fiat_currency| quote_type == FiatQuoteType::Buy || fiat_currency.is_sell_supported.unwrap_or(false))
        .filter_map(|fiat_currency| fiat_currency.code.to_uppercase().parse::<Currency>().ok().map(|currency| (currency, fiat_currency)))
        .flat_map(|(currency, fiat_currency)| {
            let (min_amount, max_amount) = match quote_type {
                FiatQuoteType::Buy => (fiat_currency.min_buy_amount, fiat_currency.max_buy_amount),
                FiatQuoteType::Sell => (fiat_currency.min_sell_amount, fiat_currency.max_sell_amount),
            };
            DEFAULT_PAYMENT_METHODS.map(|payment_type| FiatAssetLimits {
                currency: currency.clone(),
                payment_type,
                min_amount,
                max_amount,
            })
        })
        .collect()
}

pub fn map_asset_chain(asset: Asset) -> Option<Chain> {
    match asset.metadata?.network_code.as_str() {
        "ethereum" => Some(Chain::Ethereum),
        "binance_smart_chain" | "bnb_chain" => Some(Chain::SmartChain),
        "solana" => Some(Chain::Solana),
        "arbitrum" => Some(Chain::Arbitrum),
        "base" => Some(Chain::Base),
        "avalanche_c_chain" => Some(Chain::AvalancheC),
        "optimism" => Some(Chain::Optimism),
        "polygon" => Some(Chain::Polygon),
        "tron" => Some(Chain::Tron),
        "aptos" => Some(Chain::Aptos),
        "bitcoin" => Some(Chain::Bitcoin),
        "bitcoin_cash" => Some(Chain::BitcoinCash),
        "dogecoin" => Some(Chain::Doge),
        "zcash" => Some(Chain::Zcash),
        "litecoin" => Some(Chain::Litecoin),
        "ripple" => Some(Chain::Xrp),
        "sui" => Some(Chain::Sui),
        "ton" => Some(Chain::Ton),
        "cosmos" => Some(Chain::Cosmos),
        "near" => Some(Chain::Near),
        "linea" => Some(Chain::Linea),
        "zksync" => Some(Chain::ZkSync),
        "celo" => Some(Chain::Celo),
        "stellar" => Some(Chain::Stellar),
        "algorand" => Some(Chain::Algorand),
        "polkadot" => Some(Chain::Polkadot),
        "berachain" => Some(Chain::Berachain),
        "sonic" => Some(Chain::Sonic),
        "celestia" => Some(Chain::Celestia),
        "noble" => Some(Chain::Noble),
        "worldchain" => Some(Chain::World),
        "injective" => Some(Chain::Injective),
        "cardano" => Some(Chain::Cardano),
        "fantom" => Some(Chain::Fantom),
        "monad" => Some(Chain::Monad),
        "robinhood" => Some(Chain::Robinhood),
        "hyperevm" => Some(Chain::Hyperliquid),
        "hypercore" => Some(Chain::HyperCore),
        "arc" => Some(Chain::Arc),
        "tempo" => Some(Chain::Tempo),
        "plasma" => Some(Chain::Plasma),
        _ => None,
    }
}

pub fn map_order(payload: Transaction) -> FiatTransactionUpdate {
    let transaction_id = payload.external_transaction_id.clone().unwrap_or_else(|| payload.id.clone());
    let provider_transaction_id = (transaction_id != payload.id).then_some(payload.id.clone());
    let transaction_type = if payload.base_currency.currency_type == FiatCurrencyType::Fiat { FiatQuoteType::Buy } else { FiatQuoteType::Sell };
    let currency_amount = match transaction_type {
        FiatQuoteType::Buy => payload.base_currency_amount.unwrap_or_default(),
        FiatQuoteType::Sell => payload.quote_currency_amount.unwrap_or_default(),
    };
    let status = map_status(&payload.status);
    let fee_provider = payload.fee_amount.unwrap_or_default();
    let fee_network = payload.network_fee_amount.unwrap_or_default();
    let fee_partner = payload.extra_fee_amount.unwrap_or_default();

    let fiat_amount = match transaction_type {
        FiatQuoteType::Buy => currency_amount + fee_provider + fee_network + fee_partner,
        FiatQuoteType::Sell => currency_amount,
    };
    let fiat_currency = match transaction_type {
        FiatQuoteType::Buy => Some(payload.base_currency.code.as_str()),
        FiatQuoteType::Sell => payload.quote_currency.as_ref().map(|currency| currency.code.as_str()),
    }
    .map(str::to_ascii_uppercase);

    FiatTransactionUpdate {
        transaction_id,
        provider_transaction_id,
        status,
        transaction_hash: payload.crypto_transaction_id,
        fiat_amount: Some(fiat_amount),
        fiat_currency,
        reason: (status == FiatTransactionStatus::Failed).then(|| map_failure_reason(payload.failure_reason.as_deref().unwrap_or(&payload.status))),
    }
}

fn map_status(status: &str) -> FiatTransactionStatus {
    match status {
        "pending" | "waitingForDeposit" | "requoteRequired" => FiatTransactionStatus::Pending,
        "failed" => FiatTransactionStatus::Failed,
        "completed" => FiatTransactionStatus::Complete,
        _ if status.starts_with("waiting") => FiatTransactionStatus::Pending,
        _ => FiatTransactionStatus::Unknown,
    }
}

fn map_failure_reason(reason: &str) -> FiatFailureReason {
    match reason {
        "cancelled" | "cancelled_by_customer" => FiatFailureReason::Cancelled,
        "timeout_deposit" | "timeout_bank_transfer" | "timeout_3d_secure" | "timeout_card_verification" | "timeout_kyc_verification" | "interac_transaction_timeout" => FiatFailureReason::Expired,
        "payment_authorization_declined" | "payment_authorization_error" | "card_not_supported" | "instant_ach_failure" | "paypal_payment_failed" | "venmo_payment_failed" | "revolut_payment_declined" | "revolut_payment_failed" => {
            FiatFailureReason::PaymentDeclined
        }
        "cash_app_insufficient_funds" => FiatFailureReason::InsufficientFunds,
        "daily_purchase_limit_exceeded" | "cash_app_limit_reached" => FiatFailureReason::LimitExceeded,
        "rejected_kyc" | "interac_personal_info_mismatch" => FiatFailureReason::VerificationFailed,
        "rejected_card" | "rejected_other" => FiatFailureReason::SecurityRejected,
        "rejected_travel_rule" => FiatFailureReason::Restricted,
        "refund" => FiatFailureReason::Refunded,
        _ => FiatFailureReason::Other(reason.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::moonpay::client::MoonPayClient;
    use primitives::asset_constants::{HYPERCORE_SPOT_USDC_ASSET_ID, HYPEREVM_USDC_ASSET_ID, PLASMA_USDT_ASSET_ID, ROBINHOOD_USDG_ASSET_ID, STELLAR_USDC_ASSET_ID, TEMPO_BRIDGED_USDC_ASSET_ID, TEMPO_PATHUSD_ASSET_ID, TEMPO_USDT0_ASSET_ID};
    use primitives::{AssetId, FiatFailureReason, FiatTransactionStatus, FiatTransactionUpdate};

    #[test]
    fn test_map_catalog_assets() {
        let assets: Vec<Asset> = serde_json::from_str(include_str!("../../../testdata/moonpay/assets_new_networks.json")).unwrap();
        let fiat_currencies: Vec<Asset> = serde_json::from_str(include_str!("../../../testdata/moonpay/assets.json")).unwrap();
        let buy_limits = map_limits(&fiat_currencies, FiatQuoteType::Buy);
        let expected = [
            ("eth_robinhood", AssetId::from_chain(Chain::Robinhood)),
            ("hype_hyperevm", AssetId::from_chain(Chain::Hyperliquid)),
            ("pathusd_tempo", TEMPO_PATHUSD_ASSET_ID.clone()),
            ("usdce_tempo", TEMPO_BRIDGED_USDC_ASSET_ID.clone()),
            ("usdc_hyperevm", HYPEREVM_USDC_ASSET_ID.clone()),
            ("usdg_robinhood", ROBINHOOD_USDG_ASSET_ID.clone()),
            ("usdt0_plasma", PLASMA_USDT_ASSET_ID.clone()),
            ("usdt0_tempo", TEMPO_USDT0_ASSET_ID.clone()),
            ("hype_hypercore", AssetId::from_chain(Chain::HyperCore)),
            ("usdc_arc", AssetId::from_chain(Chain::Arc)),
            ("usdc_hypercore", HYPERCORE_SPOT_USDC_ASSET_ID.clone()),
        ];
        assert_eq!(assets.len(), expected.len());

        for (asset, (code, asset_id)) in assets.into_iter().zip(expected) {
            let network = asset.metadata.as_ref().unwrap().network_code.clone();
            let mapped = MoonPayClient::map_asset(asset, &buy_limits, &[]).unwrap();

            assert_eq!(mapped.asset_id(), Some(asset_id));
            assert_eq!((mapped.id.as_str(), mapped.symbol.as_str(), mapped.network), (code, code, Some(network)));
            assert_eq!((mapped.enabled, mapped.is_buy_enabled, mapped.is_sell_enabled), (true, true, false));
            assert_eq!((mapped.buy_limits.len(), mapped.sell_limits.len()), (6, 0));
        }
    }

    #[test]
    fn test_map_webhook() {
        assert_eq!(
            map_webhook(serde_json::from_str(include_str!("../../../testdata/moonpay/webhook_buy_complete.json")).unwrap()).unwrap(),
            FiatWebhook::Transaction(FiatTransactionUpdate {
                transaction_id: "55555555-6666-4777-8888-999999999999".to_string(),
                provider_transaction_id: None,
                status: FiatTransactionStatus::Failed,
                transaction_hash: None,
                fiat_amount: Some(20.0),
                fiat_currency: Some("USD".to_string()),
                reason: Some(FiatFailureReason::Other("failed".to_string())),
            })
        );
        assert_eq!(
            map_webhook(serde_json::from_str(include_str!("../../../testdata/moonpay/webhook_sell_complete_.json")).unwrap()).unwrap(),
            FiatWebhook::Transaction(FiatTransactionUpdate {
                transaction_id: "44444444-5555-4666-8777-888888888888".to_string(),
                provider_transaction_id: None,
                status: FiatTransactionStatus::Pending,
                transaction_hash: None,
                fiat_amount: Some(3123.07),
                fiat_currency: Some("USD".to_string()),
                reason: None,
            })
        );
        assert_eq!(
            map_webhook(serde_json::from_str(include_str!("../../../testdata/moonpay/sell_transaction_complete.json")).unwrap()).unwrap(),
            FiatWebhook::Transaction(FiatTransactionUpdate {
                transaction_id: "33333333-4444-4555-8666-777777777777".to_string(),
                provider_transaction_id: None,
                status: FiatTransactionStatus::Complete,
                transaction_hash: Some("0xabc123456789".to_string()),
                fiat_amount: Some(3123.07),
                fiat_currency: Some("USD".to_string()),
                reason: None,
            })
        );
        assert_eq!(
            map_webhook(serde_json::from_str(include_str!("../../../testdata/moonpay/webhook_transaction_abandoned.json")).unwrap()).unwrap(),
            FiatWebhook::None
        );
    }

    #[test]
    fn test_map_status() {
        for status in ["pending", "waitingPayment", "waitingAuthorization", "waitingForDeposit", "requoteRequired"] {
            assert_eq!(map_status(status), FiatTransactionStatus::Pending, "{status}");
        }
        assert_eq!(map_status("failed"), FiatTransactionStatus::Failed);
        assert_eq!(map_status("completed"), FiatTransactionStatus::Complete);
        assert_eq!(map_status("unexpected"), FiatTransactionStatus::Unknown);
    }

    #[test]
    fn test_map_order_sell_failed() {
        let webhook_data: Transaction = serde_json::from_str(include_str!("../../../testdata/moonpay/transaction_sell_failed.json")).unwrap();

        let result = map_order(webhook_data);

        assert_eq!(
            result,
            FiatTransactionUpdate {
                transaction_id: "33333333-4444-4555-8666-777777777777".to_string(),
                provider_transaction_id: None,
                status: FiatTransactionStatus::Failed,
                transaction_hash: None,
                fiat_amount: Some(8419.77),
                fiat_currency: Some("USD".to_string()),
                reason: Some(FiatFailureReason::Expired),
            }
        );
    }

    #[test]
    fn test_map_order_buy_waiting_payment() {
        let payload: Transaction = serde_json::from_value(serde_json::json!({
            "id": "9a1a7efe-c6f1-4c69-ad9f-6abd2a7c6385",
            "externalTransactionId": null,
            "status": "waitingPayment",
            "baseCurrencyAmount": 66.53,
            "quoteCurrencyAmount": null,
            "baseCurrency": {
                "code": "eur",
                "metadata": null,
                "type": "fiat",
                "isSuspended": false,
                "isBaseAsset": false,
                "isSellSupported": true,
                "notAllowedCountries": [],
                "minBuyAmount": 20.0,
                "maxBuyAmount": 30000.0,
                "minSellAmount": null,
                "maxSellAmount": null
            },
            "quoteCurrency": null,
            "cryptoTransactionId": null,
            "networkFeeAmount": 0.81,
            "extraFeeAmount": 0.67,
            "feeAmount": 3.99
        }))
        .unwrap();

        let result = map_order(payload);

        assert_eq!(
            result,
            FiatTransactionUpdate {
                transaction_id: "9a1a7efe-c6f1-4c69-ad9f-6abd2a7c6385".to_string(),
                provider_transaction_id: None,
                status: FiatTransactionStatus::Pending,
                transaction_hash: None,
                fiat_amount: Some(72.0),
                fiat_currency: Some("EUR".to_string()),
                reason: None,
            }
        );
    }

    #[test]
    fn test_map_assets_limits_in_fiat_currency() {
        let currencies: Vec<Asset> = serde_json::from_str(include_str!("../../../testdata/moonpay/assets.json")).unwrap();

        let assets = MoonPayClient::map_assets(currencies);
        let cardano = assets.iter().find(|asset| asset.id == "ada").unwrap();
        let limit = |limits: &[FiatAssetLimits], currency: Currency| {
            limits
                .iter()
                .find(|limit| limit.currency == currency && limit.payment_type == PaymentType::Card)
                .map(|limit| (limit.min_amount, limit.max_amount))
        };

        assert_eq!(assets.len(), 3);
        assert_eq!((cardano.enabled, cardano.is_buy_enabled, cardano.is_sell_enabled), (true, true, true));
        assert_eq!(limit(&cardano.buy_limits, Currency::USD), Some((Some(20.0), Some(30000.0))));
        assert_eq!(limit(&cardano.buy_limits, Currency::BRL), Some((Some(130.0), Some(65000.0))));
        assert_eq!(limit(&cardano.sell_limits, Currency::USD), Some((None, None)));
        assert_eq!(limit(&cardano.sell_limits, Currency::BRL), None);
        assert_eq!((cardano.buy_limits.len(), cardano.sell_limits.len()), (6, 3));
        assert!(assets.iter().filter(|asset| !asset.is_sell_enabled).all(|asset| asset.sell_limits.is_empty()));
    }

    #[test]
    fn test_skip_token_without_contract() {
        assert!(MoonPayClient::map_asset(Asset::mock("sweat_near", "near", None, false), &[], &[]).is_none());
        assert!(MoonPayClient::map_asset(Asset::mock("near", "near", None, true), &[], &[]).is_some());
    }

    #[test]
    fn test_map_stellar_and_xrp_token_ids() {
        let asset_id = |code: &str, network_code: &str, contract_address: &str| MoonPayClient::map_asset(Asset::mock(code, network_code, Some(contract_address), false), &[], &[]).and_then(|asset| asset.asset_id());

        assert_eq!(asset_id("usdc_xlm", "stellar", "USDC-GA5ZSEJYB37JRC5AVCIA5MOP4RHTM335X2KGX3IHOJAPP5RE34K4KZVN"), Some(STELLAR_USDC_ASSET_ID.clone()));
        assert_eq!(
            asset_id("rlusd_xrp", "ripple", "524C555344000000000000000000000000000000.rMxCKbEDwqr76QuheSUMdEGf4B9xJ8m5De"),
            Some(AssetId::from_token(Chain::Xrp, "rMxCKbEDwqr76QuheSUMdEGf4B9xJ8m5De"))
        );
    }
}
