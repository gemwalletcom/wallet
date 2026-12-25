use crate::model::{FiatProviderAsset, filter_token_id};
use primitives::asset_constants::{APTOS_USDC_TOKEN_ID, TON_USDT_TOKEN_ID};
use primitives::currency::Currency;
use primitives::fiat_assets::FiatAssetLimits;
use primitives::{Chain, FiatFailureReason, FiatOrder, FiatProviderName, FiatPurchase, FiatTransactionStatus, FiatTransactionUpdate, PaymentType};
use serde_json::Value;

use super::models::{Asset, FiatCurrency, Order};

pub fn map_asset_chain(chain: &str) -> Option<Chain> {
    match chain {
        "BTC" => Some(Chain::Bitcoin),
        "LTC" => Some(Chain::Litecoin),
        "ETH" => Some(Chain::Ethereum),
        "TRON" => Some(Chain::Tron),
        "BSC" | "BNB" => Some(Chain::SmartChain),
        "SOL" => Some(Chain::Solana),
        "MATIC" => Some(Chain::Polygon),
        "ATOM" => Some(Chain::Cosmos),
        "AVAX-C" => Some(Chain::AvalancheC),
        "XRP" => Some(Chain::Xrp),
        "FTM" => Some(Chain::Fantom),
        "DOGE" => Some(Chain::Doge),
        "APT" => Some(Chain::Aptos),
        "TON" => Some(Chain::Ton),
        "SUI" => Some(Chain::Sui),
        "NEAR" => Some(Chain::Near),
        "CELO" => Some(Chain::Celo),
        "THORCHAIN" => Some(Chain::Thorchain),
        "XLM" => Some(Chain::Stellar),
        "ADA" => Some(Chain::Cardano),
        "DOT" => Some(Chain::Polkadot),
        "ALGO" => Some(Chain::Algorand),
        "ZKSYNC2" => Some(Chain::ZkSync),
        "BCH" => Some(Chain::BitcoinCash),
        "WLD" => Some(Chain::World),
        "OPTIMISM" => Some(Chain::Optimism),
        "LINEA" => Some(Chain::Linea),
        "UNICHAIN" => Some(Chain::Unichain),
        "ARB" => Some(Chain::Arbitrum),
        "BASE" => Some(Chain::Base),
        "S" => Some(Chain::Sonic),
        "INJ" => Some(Chain::Injective),
        "SEI" => Some(Chain::SeiEvm),
        "MNT" => Some(Chain::Mantle),
        _ => None,
    }
}

fn map_token_id(symbol: &str, chain: &str) -> Option<String> {
    match (symbol, chain) {
        ("USDC", "APT") => Some(APTOS_USDC_TOKEN_ID.to_string()),
        ("USDT", "TON") => Some(TON_USDT_TOKEN_ID.to_string()),
        _ => None,
    }
}

fn map_asset_code(symbol: &str, blockchain: &str) -> String {
    format!("{symbol}-{blockchain}")
}

fn map_purchase(order: &Order) -> Option<FiatPurchase> {
    let crypto = order.crypto.as_ref()?;

    Some(FiatPurchase {
        asset_code: map_asset_code(&crypto.id, &crypto.blockchain),
        wallet_address: order.wallet_address.clone()?,
        fiat_amount: order.fiat_amount,
        fiat_currency: order.fiat.to_ascii_uppercase(),
        crypto_amount: order.crypto_amount.clone()?,
    })
}

pub fn map_order(order: Order) -> Result<FiatOrder, Box<dyn std::error::Error + Send + Sync>> {
    let purchase = match order.order_type.as_str() {
        "BUY" => map_purchase(&order),
        "SELL" => None,
        _ => return Err(format!("Unsupported Banxa order type: {}", order.order_type).into()),
    };

    let provider_order_id = order.id.clone();
    let transaction_id = order.external_order_id.clone().unwrap_or_else(|| provider_order_id.clone());
    let provider_transaction_id = (transaction_id != provider_order_id).then_some(provider_order_id);

    let status = map_status(&order.status);

    Ok(FiatOrder {
        update: FiatTransactionUpdate {
            transaction_id,
            provider_transaction_id,
            status,
            transaction_hash: order.transaction_hash,
            fiat_amount: Some(order.fiat_amount),
            fiat_currency: Some(order.fiat.to_ascii_uppercase()),
            reason: (status == FiatTransactionStatus::Failed).then(|| map_failure_reason(&order.status)),
        },
        purchase,
    })
}

pub fn map_webhook_data(data: Value) -> Result<String, serde_json::Error> {
    Ok(serde_json::from_value::<super::models::Webhook>(data)?.order_id)
}

fn map_status(status: &str) -> FiatTransactionStatus {
    match status {
        "pendingPayment" | "waitingPayment" | "paymentReceived" | "inProgress" | "coinTransferred" | "cryptoTransferred" | "extraVerification" => FiatTransactionStatus::Pending,
        "cancelled" | "declined" | "expired" | "refunded" => FiatTransactionStatus::Failed,
        "complete" | "completed" | "succeeded" => FiatTransactionStatus::Complete,
        _ => FiatTransactionStatus::Unknown,
    }
}

fn map_failure_reason(reason: &str) -> FiatFailureReason {
    match reason {
        "cancelled" => FiatFailureReason::Cancelled,
        "declined" => FiatFailureReason::PaymentDeclined,
        "expired" => FiatFailureReason::Expired,
        "refunded" => FiatFailureReason::Refunded,
        _ => FiatFailureReason::Other(reason.to_string()),
    }
}

fn map_asset_base(asset: Asset, buy_limits: Vec<FiatAssetLimits>, sell_limits: Vec<FiatAssetLimits>) -> Vec<FiatProviderAsset> {
    let symbol = asset.id.clone();
    let is_buy_enabled = !buy_limits.is_empty();
    let is_sell_enabled = !sell_limits.is_empty();

    asset
        .blockchains
        .into_iter()
        .map(|blockchain| {
            let chain = map_asset_chain(blockchain.id.as_str());
            let token_id = filter_token_id(chain, blockchain.address).or_else(|| map_token_id(&symbol, &blockchain.id));
            let chain = chain.filter(|chain| token_id.is_some() || primitives::Asset::from_chain(*chain).symbol.eq_ignore_ascii_case(&symbol));

            FiatProviderAsset {
                id: map_asset_code(&symbol, &blockchain.id),
                provider: FiatProviderName::Banxa,
                chain,
                symbol: symbol.clone(),
                token_id,
                network: Some(blockchain.id),
                enabled: true,
                is_buy_enabled,
                is_sell_enabled,
                unsupported_countries: Some(blockchain.unsupported_countries.list_map()),
                buy_limits: buy_limits.clone(),
                sell_limits: sell_limits.clone(),
            }
        })
        .collect()
}

pub fn map_asset_with_limits(asset: Asset, buy_fiat_currencies: &[FiatCurrency], sell_fiat_currencies: &[FiatCurrency]) -> Vec<FiatProviderAsset> {
    map_asset_base(asset, map_limits(buy_fiat_currencies), map_limits(sell_fiat_currencies))
}

fn map_limits(fiat_currencies: &[FiatCurrency]) -> Vec<FiatAssetLimits> {
    fiat_currencies
        .iter()
        .filter_map(|fiat_currency| fiat_currency.id.parse::<Currency>().ok().map(|currency| (currency, fiat_currency)))
        .flat_map(|(currency, fiat_currency)| {
            fiat_currency
                .supported_payment_methods
                .iter()
                .filter_map(|payment_method| {
                    let payment_type = map_payment_type(payment_method.id.as_str())?;

                    Some(FiatAssetLimits {
                        currency: currency.clone(),
                        payment_type,
                        min_amount: Some(payment_method.minimum),
                        max_amount: Some(payment_method.maximum),
                    })
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

fn map_payment_type(payment_id: &str) -> Option<PaymentType> {
    match payment_id {
        "debit-credit-card" => Some(PaymentType::Card),
        "google-pay" => Some(PaymentType::GooglePay),
        "apple-pay" => Some(PaymentType::ApplePay),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use crate::providers::banxa::models::{Asset, FiatCurrency, Order};
    use primitives::asset_constants::{APTOS_USDC_ASSET_ID, TON_USDT_ASSET_ID};
    use primitives::currency::Currency;
    use primitives::{AssetId, Chain, FiatFailureReason, FiatOrder, FiatPurchase, FiatTransactionStatus, FiatTransactionUpdate, PaymentType};

    use super::{map_asset_with_limits, map_limits, map_order};

    #[test]
    fn test_map_asset_with_limits() {
        let assets: Vec<Asset> = serde_json::from_str(include_str!("../../../testdata/banxa/assets_aptos.json")).unwrap();
        let asset_ids: Vec<(String, Option<AssetId>)> = assets.into_iter().flat_map(|asset| map_asset_with_limits(asset, &[], &[])).map(|asset| (asset.id.clone(), asset.asset_id())).collect();

        assert_eq!(
            asset_ids,
            vec![
                ("APT-APT".to_string(), Some(Chain::Aptos.as_asset_id())),
                ("USDC-APT".to_string(), Some(APTOS_USDC_ASSET_ID.clone())),
                ("USDT-APT".to_string(), None),
            ]
        );
    }

    #[test]
    fn test_map_asset_without_address() {
        let assets: Vec<Asset> = serde_json::from_str(include_str!("../../../testdata/banxa/assets_ton.json")).unwrap();
        let asset_ids: Vec<(String, Option<AssetId>)> = assets.into_iter().flat_map(|asset| map_asset_with_limits(asset, &[], &[])).map(|asset| (asset.id.clone(), asset.asset_id())).collect();

        assert_eq!(asset_ids, vec![("GRAM-TON".to_string(), Some(Chain::Ton.as_asset_id())), ("USDT-TON".to_string(), Some(TON_USDT_ASSET_ID.clone()))]);
    }

    #[test]
    fn test_map_asset_zksync_base_token_is_native() {
        let assets: Vec<Asset> = serde_json::from_str(include_str!("../../../testdata/banxa/assets_zksync.json")).unwrap();
        let asset_ids: Vec<(String, Option<AssetId>)> = assets.into_iter().flat_map(|asset| map_asset_with_limits(asset, &[], &[])).map(|asset| (asset.id.clone(), asset.asset_id())).collect();

        assert_eq!(asset_ids, vec![("ETH-ZKSYNC2".to_string(), Some(Chain::ZkSync.as_asset_id()))]);
    }

    #[test]
    fn map_order_maps_sell_failure() {
        let response: Order = serde_json::from_str(include_str!("../../../testdata/banxa/transaction_sell_failed.json")).unwrap();
        let result = map_order(response).unwrap();

        assert_eq!(
            result,
            FiatOrder {
                update: FiatTransactionUpdate {
                    transaction_id: "123".to_string(),
                    provider_transaction_id: None,
                    status: FiatTransactionStatus::Failed,
                    transaction_hash: None,
                    fiat_amount: Some(595.3),
                    fiat_currency: Some("USD".to_string()),
                    reason: Some(FiatFailureReason::Expired),
                },
                purchase: None,
            }
        );
    }

    #[test]
    fn test_map_order_without_external_order_id() {
        let response: Order = serde_json::from_str(include_str!("../../../testdata/banxa/order_complete.json")).unwrap();

        assert_eq!(
            map_order(response).unwrap(),
            FiatOrder {
                update: FiatTransactionUpdate {
                    transaction_id: "banxa_order_123".to_string(),
                    provider_transaction_id: None,
                    status: FiatTransactionStatus::Complete,
                    transaction_hash: Some("0xhash".to_string()),
                    fiat_amount: Some(100.5),
                    fiat_currency: Some("USD".to_string()),
                    reason: None,
                },
                purchase: Some(FiatPurchase {
                    asset_code: "USDT-ETH".to_string(),
                    wallet_address: "0x5615deb798bb3e4dfa0139dfa1b3d433cc23b72f".to_string(),
                    fiat_amount: 100.5,
                    fiat_currency: "USD".to_string(),
                    crypto_amount: "99.25".to_string(),
                }),
            }
        );
    }

    #[test]
    fn map_order_prefers_external_order_id_for_reconciliation() {
        let result = map_order(Order {
            id: "banxa_order_123".to_string(),
            external_order_id: Some("quote_123".to_string()),
            status: "completed".to_string(),
            fiat: "usd".to_string(),
            fiat_amount: 100.0,
            transaction_hash: Some("tx_hash".to_string()),
            order_type: "BUY".to_string(),
            crypto: None,
            crypto_amount: None,
            wallet_address: None,
        })
        .unwrap();

        assert_eq!(
            result,
            FiatOrder {
                update: FiatTransactionUpdate {
                    transaction_id: "quote_123".to_string(),
                    provider_transaction_id: Some("banxa_order_123".to_string()),
                    status: FiatTransactionStatus::Complete,
                    transaction_hash: Some("tx_hash".to_string()),
                    fiat_amount: Some(100.0),
                    fiat_currency: Some("USD".to_string()),
                    reason: None,
                },
                purchase: None,
            }
        );
    }

    #[test]
    fn map_limits_maps_supported_payment_methods() {
        let fiat_currencies: Vec<FiatCurrency> = serde_json::from_str(include_str!("../../../testdata/banxa/fiat_currencies.json")).unwrap();
        let buy_limits = map_limits(&fiat_currencies);

        assert_eq!(buy_limits.len(), 4);

        let eur_card_limit = buy_limits.iter().find(|limit| limit.currency == Currency::EUR && limit.payment_type == PaymentType::Card).unwrap();
        assert_eq!(eur_card_limit.min_amount, Some(20.0));
        assert_eq!(eur_card_limit.max_amount, Some(15000.0));

        let usd_google_pay_limit = buy_limits.iter().find(|limit| limit.currency == Currency::USD && limit.payment_type == PaymentType::GooglePay).unwrap();
        assert_eq!(usd_google_pay_limit.min_amount, Some(20.0));
        assert_eq!(usd_google_pay_limit.max_amount, Some(15000.0));
    }
}
