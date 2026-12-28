use std::error::Error;
use std::sync::Arc;

use localizer::{LanguageLocalizer, TransactionAction};
use number_formatter::{ValueFormatter, ValueStyle};
use primitives::{
    AddressFormatStyle, AddressFormatter, Asset, AssetVecExt, Chain, DeviceSubscription, FiatQuoteType, Transaction, TransactionNFTTransferMetadata, TransactionPerpetualMetadata, TransactionState, TransactionSwapMetadata, TransactionType,
    VerificationStatus,
};
use push_notification::{GorushNotification, PushNotification};
use storage::DatabaseError;

use pusher::Message;

use super::repository::Repository;

pub struct Pusher {
    repository: Arc<dyn Repository>,
}

fn format_currency(value: f64) -> String {
    format!("${}", ValueFormatter::format_f64(ValueStyle::Auto, value.abs()))
}

impl Pusher {
    pub(crate) fn new(repository: Arc<dyn Repository>) -> Self {
        Self { repository }
    }

    pub async fn get_address(&self, chain: Chain, address: &str) -> Result<String, Box<dyn Error + Send + Sync>> {
        let scan_address = match self.repository.get_scan_address(chain, address.to_string()).await {
            Ok(scan_address) => Some(scan_address),
            Err(DatabaseError::ConnectionPool) => return Err(DatabaseError::ConnectionPool.into()),
            Err(_) => None,
        };
        let name = scan_address
            .filter(|scan_address| scan_address.verification_status() != VerificationStatus::Suspicious)
            .and_then(|scan_address| scan_address.name);
        Ok(name.unwrap_or_else(|| AddressFormatter::format(address, Some(chain), AddressFormatStyle::Short)))
    }

    pub fn fiat_transaction_message(localizer: &LanguageLocalizer, quote_type: &FiatQuoteType, provider_name: &str, asset: &Asset, crypto_value: &str) -> Result<Message, Box<dyn Error + Send + Sync>> {
        let crypto_amount = ValueFormatter::format_with_symbol(ValueStyle::Auto, crypto_value, asset.decimals, &asset.symbol)?;
        let title = match quote_type {
            FiatQuoteType::Buy => localizer.notification_fiat_purchase_title(&crypto_amount),
            FiatQuoteType::Sell => localizer.notification_fiat_sale_title(&crypto_amount),
        };
        Ok(Message {
            title,
            message: Some(localizer.notification_received_description(provider_name)),
        })
    }

    fn failed_message(localizer: &LanguageLocalizer, transaction: &Transaction, to_address: &str) -> Option<Message> {
        let (action, message) = match transaction.transaction_type {
            TransactionType::Transfer | TransactionType::TransferNFT => (TransactionAction::Transfer, Some(localizer.notification_sent_description(to_address))),
            TransactionType::Swap => (TransactionAction::Swap, None),
            TransactionType::TokenApproval => (TransactionAction::TokenApproval, None),
            TransactionType::StakeDelegate | TransactionType::EarnDeposit => (TransactionAction::Stake, None),
            TransactionType::StakeUndelegate => (TransactionAction::Unstake, None),
            TransactionType::StakeRedelegate => (TransactionAction::Redelegate, None),
            TransactionType::StakeRewards => (TransactionAction::ClaimRewards, None),
            TransactionType::StakeWithdraw | TransactionType::EarnWithdraw => (TransactionAction::Withdraw, None),
            TransactionType::StakeFreeze => (TransactionAction::Freeze, None),
            TransactionType::StakeUnfreeze => (TransactionAction::Unfreeze, None),
            TransactionType::SmartContractCall => (TransactionAction::SmartContract, None),
            TransactionType::AssetActivation | TransactionType::PerpetualOpenPosition | TransactionType::PerpetualClosePosition | TransactionType::PerpetualModifyPosition => return None,
        };
        Some(Message {
            title: localizer.notification_transaction_failed_title(action),
            message,
        })
    }

    fn refunded_message(localizer: &LanguageLocalizer, transaction: &Transaction, assets: &[Asset]) -> Result<Message, Box<dyn Error + Send + Sync>> {
        let refund = transaction.swap_metadata().and_then(|metadata| metadata.refund);
        let message = refund
            .and_then(|refund| assets.iter().find(|asset| asset.id == refund.asset_id).map(|asset| (refund, asset)))
            .map(|(refund, asset)| ValueFormatter::format_with_symbol(ValueStyle::Auto, &refund.value, asset.decimals, &asset.symbol))
            .transpose()?;
        Ok(Message {
            title: localizer.notification_swap_refunded_title(),
            message,
        })
    }

    pub fn message(localizer: LanguageLocalizer, transaction: &Transaction, address: &str, assets: &Vec<Asset>, to_address: &str, from_address: &str) -> Result<Option<Message>, Box<dyn Error + Send + Sync>> {
        if transaction.state.is_failed()
            && let Some(message) = Self::failed_message(&localizer, transaction, to_address)
        {
            return Ok(Some(message));
        }
        let asset = assets.asset_result(transaction.asset_id.clone())?;
        let amount = ValueFormatter::format_with_symbol(ValueStyle::Auto, &transaction.value, asset.decimals, &asset.symbol)?;

        let message: Result<Message, Box<dyn Error + Send + Sync>> = match transaction.transaction_type {
            TransactionType::Transfer | TransactionType::SmartContractCall => {
                let is_sent = transaction.is_sent(address.to_string());
                let title = localizer.notification_transfer_title(is_sent, &amount);
                let message = localizer.notification_transfer_description(is_sent, to_address, from_address);
                Ok(Message { title, message: Some(message) })
            }
            TransactionType::TransferNFT => {
                let metadata = transaction.metadata.clone().ok_or("Missing metadata")?;
                let metadata: TransactionNFTTransferMetadata = serde_json::from_value(metadata)?;
                let nft_asset_id = metadata.asset_id;
                let name = if let Some(name) = metadata.name {
                    name
                } else if nft_asset_id.token_id.len() < 6 {
                    format!("#{}", nft_asset_id.token_id)
                } else {
                    format!("#{}...", nft_asset_id.token_id.get(..6).unwrap_or(&nft_asset_id.token_id))
                };
                let is_sent = transaction.is_sent(address.to_string());
                let title = localizer.notification_nft_transfer_title(is_sent, &name);
                let message = localizer.notification_transfer_description(is_sent, to_address, from_address);
                Ok(Message { title, message: Some(message) })
            }
            TransactionType::TokenApproval => Ok(Message {
                title: localizer.notification_token_approval_title(asset.symbol.as_str()),
                message: Some(localizer.notification_sent_description(to_address)),
            }),
            TransactionType::StakeDelegate | TransactionType::EarnDeposit => Ok(Message {
                title: localizer.notification_stake_title(&amount),
                message: Some(localizer.notification_sent_description(to_address)),
            }),
            TransactionType::StakeUndelegate => Ok(Message {
                title: localizer.notification_unstake_title(&amount),
                message: Some(localizer.notification_received_description(to_address)),
            }),
            TransactionType::StakeRedelegate => Ok(Message {
                title: localizer.notification_redelegate_title(&amount),
                message: Some(localizer.notification_sent_description(to_address)),
            }),
            TransactionType::StakeRewards => Ok(Message {
                title: localizer.notification_claim_rewards_title(&amount),
                message: None,
            }),
            TransactionType::StakeWithdraw | TransactionType::EarnWithdraw => Ok(Message {
                title: localizer.notification_withdraw_title(&amount),
                message: Some(localizer.notification_received_description(to_address)),
            }),
            TransactionType::Swap if transaction.state == TransactionState::Refunded => Self::refunded_message(&localizer, transaction, assets),
            TransactionType::Swap => {
                let Some(metadata) = transaction.metadata.clone() else {
                    return Ok(None);
                };
                let metadata: TransactionSwapMetadata = serde_json::from_value(metadata)?;
                let from_asset = assets.asset_result(metadata.from_asset.clone())?;
                let to_asset = assets.asset_result(metadata.to_asset.clone())?;
                let from_amount = ValueFormatter::format_with_symbol(ValueStyle::Auto, &metadata.from_value, from_asset.decimals, &from_asset.symbol)?;
                let to_amount = ValueFormatter::format_with_symbol(ValueStyle::Auto, &metadata.to_value, to_asset.decimals, &to_asset.symbol)?;

                Ok(Message {
                    title: localizer.notification_swap_title(from_asset.symbol.as_str(), to_asset.symbol.as_str()),
                    message: Some(localizer.notification_swap_description(&from_amount, &to_amount)),
                })
            }
            TransactionType::PerpetualOpenPosition | TransactionType::PerpetualClosePosition => {
                let metadata: TransactionPerpetualMetadata = serde_json::from_value(transaction.metadata.clone().ok_or("Missing metadata")?)?;
                let coin = &asset.symbol;
                let price = ValueFormatter::format_f64_currency(ValueStyle::Auto, metadata.price, "$");
                let title = match metadata.direction {
                    primitives::PerpetualDirection::Long => localizer.notification_perpetual_long_title(coin),
                    primitives::PerpetualDirection::Short => localizer.notification_perpetual_short_title(coin),
                };
                let description = if transaction.transaction_type == TransactionType::PerpetualOpenPosition {
                    localizer.notification_perpetual_open_description(&price)
                } else {
                    let pnl = format_currency(metadata.pnl);
                    if metadata.pnl >= 0.0 {
                        localizer.notification_perpetual_close_positive_description(&pnl)
                    } else {
                        localizer.notification_perpetual_close_negative_description(&pnl)
                    }
                };
                Ok(Message { title, message: Some(description) })
            }
            TransactionType::AssetActivation | TransactionType::PerpetualModifyPosition => return Ok(None),
            TransactionType::StakeFreeze => Ok(Message {
                title: localizer.notification_freeze_title(&amount),
                message: None,
            }),
            TransactionType::StakeUnfreeze => Ok(Message {
                title: localizer.notification_unfreeze_title(&amount),
                message: None,
            }),
        };
        message.map(Some)
    }

    pub async fn get_messages(&self, subscription: &DeviceSubscription, transaction: Transaction, assets: Vec<Asset>) -> Result<Vec<GorushNotification>, Box<dyn Error + Send + Sync>> {
        let transaction = transaction.finalize(vec![subscription.address.clone()]).without_utxo();

        let chain = transaction.asset_id.chain;
        let to_address = self.get_address(chain, transaction.to.as_str()).await?;
        let from_address = self.get_address(chain, transaction.from.as_str()).await?;

        let localizer = LanguageLocalizer::new_with_language(subscription.device.locale.as_ref());
        let Some(message) = Self::message(localizer, &transaction, &subscription.address, &assets, &to_address, &from_address)? else {
            return Ok(vec![]);
        };

        let data = PushNotification::new_transaction(subscription.wallet_id.clone(), &transaction, subscription.device.platform, &subscription.device.version);

        Ok(GorushNotification::from_device(subscription.device.clone(), message.title, message.message.unwrap_or_default(), data)
            .map(|push| push.with_chain(chain))
            .into_iter()
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::MemoryNotificationsRepository;
    use primitives::{ScanAddress, TransactionDirection};

    #[test]
    fn test_message_failed() {
        let assets = vec![Asset::mock_eth()];
        let failed_swap = Transaction {
            transaction_type: TransactionType::Swap,
            state: TransactionState::Reverted,
            ..Transaction::mock()
        };
        let swap = Pusher::message(LanguageLocalizer::new(), &failed_swap, "0xfrom", &assets, "0xto", "0xfrom").unwrap().unwrap();
        assert_eq!((swap.title.as_str(), swap.message), ("❌ \u{2068}Swap\u{2069}: Failed", None));

        let failed_transfer = Transaction {
            state: TransactionState::Failed,
            ..Transaction::mock()
        };
        let transfer = Pusher::message(LanguageLocalizer::new(), &failed_transfer, "0xfrom", &assets, "0xto", "0xfrom").unwrap().unwrap();
        assert_eq!((transfer.title.as_str(), transfer.message.as_deref()), ("❌ \u{2068}Transfer\u{2069}: Failed", Some("To \u{2068}0xto\u{2069}")));
    }

    #[test]
    fn test_message_refunded() {
        let usdc = Asset::mock_ethereum_usdc();
        let refunded_swap = Transaction::mock_refunded_swap(usdc.id.clone());
        let message = |assets: Vec<Asset>| Pusher::message(LanguageLocalizer::new(), &refunded_swap, "0xfrom", &assets, "0xto", "0xfrom").unwrap().unwrap();

        let known = message(vec![Asset::mock_eth(), usdc]);
        assert_eq!((known.title.as_str(), known.message.as_deref()), ("↩️ \u{2068}Swap\u{2069}: Refunded", Some("1.12 USDC")));

        let unknown = message(vec![Asset::mock_eth()]);
        assert_eq!((unknown.title.as_str(), unknown.message), ("↩️ \u{2068}Swap\u{2069}: Refunded", None));
    }

    #[tokio::test]
    async fn test_get_messages() {
        let pusher = Pusher::new(Arc::new(MemoryNotificationsRepository::default()));
        let subscription = DeviceSubscription::mock("0xfrom");
        let assets = vec![Asset::mock_eth()];
        let swap = Transaction::mock_with_state(TransactionType::Swap, TransactionState::Confirmed, TransactionDirection::Outgoing);
        let refunded_swap = Transaction::mock_with_state(TransactionType::Swap, TransactionState::Refunded, TransactionDirection::Outgoing);
        let asset_activation = Transaction::mock_with_state(TransactionType::AssetActivation, TransactionState::Confirmed, TransactionDirection::SelfTransfer);
        let modify_position = Transaction::mock_with_state(TransactionType::PerpetualModifyPosition, TransactionState::Confirmed, TransactionDirection::Outgoing);
        let titles = |notifications: Vec<GorushNotification>| notifications.into_iter().map(|notification| notification.title).collect::<Vec<_>>();

        assert_eq!(
            titles(pusher.get_messages(&subscription, Transaction::mock(), assets.clone()).await.unwrap()),
            vec!["💸 Sent: \u{2068}0.000000000001 ETH\u{2069}".to_string()]
        );
        assert_eq!(titles(pusher.get_messages(&subscription, swap, assets.clone()).await.unwrap()), Vec::<String>::new());
        assert_eq!(titles(pusher.get_messages(&subscription, refunded_swap, assets.clone()).await.unwrap()), vec!["↩️ \u{2068}Swap\u{2069}: Refunded".to_string()]);
        assert_eq!(titles(pusher.get_messages(&subscription, asset_activation, assets.clone()).await.unwrap()), Vec::<String>::new());
        assert_eq!(titles(pusher.get_messages(&subscription, modify_position, assets).await.unwrap()), Vec::<String>::new());
    }

    #[tokio::test]
    async fn test_get_address() {
        let named = ScanAddress::contract(Chain::Ethereum, "0x1111111111111111111111111111111111111111", "Uniswap Router");
        let fraudulent = ScanAddress {
            is_malicious: Some(true),
            is_verified: Some(false),
            ..ScanAddress::contract(Chain::Ethereum, "0x2222222222222222222222222222222222222222", "Fake Router")
        };
        let nameless = ScanAddress {
            name: None,
            ..ScanAddress::contract(Chain::Ethereum, "0x3333333333333333333333333333333333333333", "")
        };
        let pusher = Pusher::new(Arc::new(MemoryNotificationsRepository::new(vec![named.clone(), fraudulent.clone(), nameless.clone()])));

        assert_eq!(pusher.get_address(Chain::Ethereum, &named.address).await.unwrap(), "Uniswap Router");
        assert_eq!(pusher.get_address(Chain::Ethereum, &fraudulent.address).await.unwrap(), "0x22222...22222");
        assert_eq!(pusher.get_address(Chain::Ethereum, &nameless.address).await.unwrap(), "0x33333...33333");
        assert_eq!(pusher.get_address(Chain::Ethereum, "0x4444444444444444444444444444444444444444").await.unwrap(), "0x44444...44444");
    }

    #[test]
    fn test_format_currency() {
        assert_eq!(format_currency(5.50), "$5.50");
        assert_eq!(format_currency(-3.25), "$3.25");
        assert_eq!(format_currency(0.0), "$0");
    }
}
