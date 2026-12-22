use std::str::FromStr;

use number_formatter::{BigNumberFormatter, ValueStyle};
use primitives::{Asset, AssetPrice, Currency, DateTime, PerpetualProvider, SimulationResult, TransactionInputType};

use super::model::{ConfirmState, GemSimulationValue};
use super::rules;
use super::session::ConfirmSession;
use crate::config::image::GemImage;
use crate::models::custom_types::{GemBigInt, GemBigUint};
use crate::perpetual::GemPerpetual;
use crate::services::assets::icon::asset_icon;
use crate::services::assets::model::GemValueHeader;
use crate::services::localization::GemLocalizedText;
use crate::services::transactions::model::{GemAmountSign, GemTransactionAmount, GemTransactionHeader};
use crate::services::transactions::rules::header_amount;
use crate::services::transfer::model::GemTransferData;

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GemConfirmHeader {
    pub header: GemTransactionHeader,
    pub is_reserved: bool,
}

pub(super) fn header(session: &ConfirmSession, requested: Option<&SimulationResult>, currency: Currency) -> GemConfirmHeader {
    GemConfirmHeader {
        is_reserved: session.is_loading() && is_amountless_payment(&session.transfer),
        header: confirm_header(&session.transfer, requested, session.state.as_ref(), currency),
    }
}

fn confirm_header(transfer: &GemTransferData, requested: Option<&SimulationResult>, state: Option<&ConfirmState>, currency: Currency) -> GemTransactionHeader {
    let load = state.map(|state| &state.load);
    let sent_value = state.and_then(ConfirmState::sent_value);
    if let Some(value) = load.and_then(|load| load.simulation.simulation.as_ref()).and_then(|simulation| simulation.header.clone()) {
        return GemTransactionHeader::Value { header: value.header };
    }
    let prices = load.map(|load| load.metadata.prices.as_slice()).unwrap_or_default();
    let amount = |shows_fiat: bool| GemTransactionHeader::amount(header_amount(amount(transfer, sent_value.clone(), prices, &currency), ValueStyle::Medium, &currency, shows_fiat));
    match &transfer.input_type {
        TransactionInputType::Transfer { .. }
        | TransactionInputType::Deposit { .. }
        | TransactionInputType::Withdrawal { .. }
        | TransactionInputType::Stake { .. }
        | TransactionInputType::Earn { .. }
        | TransactionInputType::Payment { .. } => amount(true),
        TransactionInputType::Generic { .. } => match requested.and_then(|result| result.valid_header()) {
            Some(header) => GemTransactionHeader::Value {
                header: GemValueHeader::asset(asset_icon(&header.asset_id), GemLocalizedText::Text { text: String::new() }, None),
            },
            None => amount(true),
        },
        TransactionInputType::Account { .. } => amount(false),
        TransactionInputType::Swap { from_asset, to_asset, swap_data } => GemTransactionHeader::Swap {
            from: header_amount(leg(from_asset.clone(), sent_value.unwrap_or_else(|| swap_data.quote.from_value.clone()), prices), ValueStyle::Auto, &currency, true),
            to: header_amount(leg(to_asset.clone(), swap_data.quote.to_value.clone(), prices), ValueStyle::Auto, &currency, true),
        },
        TransactionInputType::TransferNft { nft_asset, .. } => GemTransactionHeader::Nft {
            image_url: GemImage::NftAsset { asset_id: nft_asset.id.to_string() }.url(),
            name: Some(nft_asset.name.clone()),
        },
        TransactionInputType::Perpetual { .. } => GemTransactionHeader::symbol(&header_asset(transfer)),
        TransactionInputType::TokenApprove { asset, approval_data } => GemTransactionHeader::Value {
            header: GemSimulationValue::new(asset.clone(), rules::approval_value_from(Some(&approval_data.value), approval_data.is_unlimited)).header,
        },
    }
}

fn is_amountless_payment(transfer: &GemTransferData) -> bool {
    transfer.input_type.get_payment_invoice().is_some() && transfer.value == GemBigInt::ZERO
}

fn header_asset(transfer: &GemTransferData) -> Asset {
    match &transfer.input_type {
        TransactionInputType::Withdrawal { .. } => GemPerpetual::new(PerpetualProvider::Hypercore).deposit_asset(),
        TransactionInputType::Transfer { .. }
        | TransactionInputType::Deposit { .. }
        | TransactionInputType::Stake { .. }
        | TransactionInputType::Earn { .. }
        | TransactionInputType::Generic { .. }
        | TransactionInputType::Payment { .. }
        | TransactionInputType::Account { .. }
        | TransactionInputType::Swap { .. }
        | TransactionInputType::TransferNft { .. }
        | TransactionInputType::Perpetual { .. }
        | TransactionInputType::TokenApprove { .. } => transfer.input_type.get_asset().clone(),
    }
}

fn amount(transfer: &GemTransferData, sent_value: Option<GemBigUint>, prices: &[AssetPrice], currency: &Currency) -> GemTransactionAmount {
    let asset = header_asset(transfer);
    let value = sent_value.or_else(|| transfer.value.to_biguint()).unwrap_or_default();
    if let Some(price) = transfer.input_type.get_payment_invoice().and_then(|invoice| invoice.price.as_ref())
        && Currency::from_str(&price.currency).is_ok_and(|price_currency| price_currency == *currency)
        && value != GemBigUint::ZERO
    {
        return GemTransactionAmount {
            price: Some(AssetPrice::new(asset.id.clone(), price.amount / BigNumberFormatter::f64_value(&value, asset.decimals), 0.0, DateTime::now())),
            asset,
            value,
            sign: GemAmountSign::None,
        };
    }
    leg(asset, value, prices)
}

fn leg(asset: Asset, value: GemBigUint, prices: &[AssetPrice]) -> GemTransactionAmount {
    GemTransactionAmount {
        price: prices.iter().find(|price| price.asset_id == asset.id).cloned(),
        asset,
        value,
        sign: GemAmountSign::None,
    }
}

#[cfg(test)]
mod tests {
    use primitives::swap::SwapData;
    use primitives::{ApprovalData, AssetId, Chain, NFTAsset, PaymentInvoice, PerpetualConfirmData, PerpetualDirection, PerpetualType, SwapProvider, TransferAmount, TransferDataExtra};

    use super::super::error::GemConfirmError;
    use super::super::model::{ConfirmState, ConfirmTransaction, GemApprovalValue, GemConfirmLoad};
    use crate::formatted_number::{GemFormattedNumber, GemNumberDisplay, GemNumberNotation, GemNumberRounding, GemNumberUnit, GemValueTone};
    use crate::precision::GemPrecision;
    use crate::services::assets::model::{GemRowText, GemValueHeaderIcon};

    use super::*;

    fn shown(transfer: &GemTransferData) -> GemConfirmHeader {
        header(&ConfirmSession::new(transfer), None, Currency::USD)
    }

    fn amount_header(header: GemConfirmHeader) -> GemValueHeader {
        match header.header {
            GemTransactionHeader::Amount { header } => header,
            other => panic!("expected an amount header, got {other:?}"),
        }
    }

    #[test]
    fn test_a_token_approval_shows_the_asset_and_what_it_approves() {
        let asset = Asset::mock();
        let unlimited = shown(&GemTransferData::mock(TransactionInputType::TokenApprove {
            asset: asset.clone(),
            approval_data: ApprovalData {
                token: asset.id.to_string(),
                spender: "0xspender".to_string(),
                value: GemBigUint::from(1u32),
                is_unlimited: true,
            },
        }));

        assert_eq!(
            unlimited.header,
            GemTransactionHeader::Value {
                header: GemSimulationValue::new(asset, GemApprovalValue::Unlimited).header
            },
            "both apps show the approved asset, not one of them a bare symbol"
        );
    }

    #[test]
    fn test_a_withdrawal_shows_the_asset_it_moves_rather_than_the_one_it_is_priced_in() {
        let header = amount_header(shown(&GemTransferData::mock(TransactionInputType::Withdrawal { asset: Asset::mock() })));

        assert_eq!(
            header.icon,
            Some(GemValueHeaderIcon::Asset {
                icon: asset_icon(&GemPerpetual::new(PerpetualProvider::Hypercore).deposit_asset().id)
            })
        );
    }

    #[test]
    fn test_a_perpetual_shows_the_market_asset_rather_than_its_collateral() {
        let market = Asset {
            id: AssetId::from_token(Chain::HyperCore, "perpetual::BTC"),
            symbol: "BTC".to_string(),
            ..Asset::from_chain(Chain::HyperCore)
        };
        let header = shown(&GemTransferData::mock(TransactionInputType::Perpetual {
            asset: market.clone(),
            perpetual_type: PerpetualType::Open {
                data: PerpetualConfirmData::mock(PerpetualDirection::Long, 0, None, None),
            },
        }));

        assert_eq!(header.header, GemTransactionHeader::symbol(&market));
        assert_eq!(amount_header(header).title, GemLocalizedText::Text { text: "BTC".to_string() });
    }

    #[test]
    fn test_a_generic_request_waits_on_the_asset_its_simulation_named() {
        let asset = Asset::mock();
        let simulation = SimulationResult {
            header: Some(primitives::SimulationHeader {
                asset_id: asset.id.clone(),
                value: Some(1u32.into()),
                is_unlimited: false,
            }),
            ..SimulationResult::default()
        };
        let request = GemTransferData::mock(TransactionInputType::mock_generic(asset.clone(), TransferDataExtra::default()));

        assert_eq!(
            header(&ConfirmSession::new(&request), Some(&simulation), Currency::USD).header,
            GemTransactionHeader::Value {
                header: GemValueHeader::asset(asset_icon(&asset.id), GemLocalizedText::Text { text: String::new() }, None)
            },
            "the head keeps its place until the asset it names is known"
        );
    }

    #[test]
    fn test_a_generic_request_without_a_simulation_header_shows_the_coins_it_sends() {
        let asset = Asset::mock();
        let request = GemTransferData {
            value: 150_000.into(),
            ..GemTransferData::mock(TransactionInputType::mock_generic(asset.clone(), TransferDataExtra::default()))
        };

        assert_eq!(
            amount_header(header(&ConfirmSession::new(&request), Some(&SimulationResult::default()), Currency::USD)).title,
            GemLocalizedText::Number {
                number: GemFormattedNumber::asset_amount(&150_000u32.into(), &asset, ValueStyle::Medium)
            },
            "an approval that also sends coins is reviewed by the coins it sends"
        );
    }

    #[test]
    fn test_the_head_shows_up_to_eight_decimals_of_the_amount_sent() {
        let payment = GemTransferData {
            value: 12_345_678u32.into(),
            ..GemTransferData::mock(TransactionInputType::Transfer { asset: Asset::mock_ethereum_usdc() })
        };

        assert_eq!(
            amount_header(shown(&payment)).title,
            GemLocalizedText::Number {
                number: GemFormattedNumber {
                    value: 12.345678,
                    unit: GemNumberUnit::Symbol { symbol: "USDC".to_string() },
                    display: GemNumberDisplay::Number {
                        precision: GemPrecision::Fraction { min: 0, max: 8 }
                    },
                    notation: GemNumberNotation::Plain,
                    tone: GemValueTone::Plain,
                    rounding: GemNumberRounding::TowardZero,
                    exact: Some("12.345678".to_string()),
                }
            },
            "every digit of a six-decimal amount, not two"
        );
    }

    #[test]
    fn test_a_swap_shows_what_it_will_send_once_the_fee_is_known() {
        let deposit = GemTransferData::mock(TransactionInputType::Swap {
            from_asset: Asset::mock_eth(),
            to_asset: Asset::mock_erc20(),
            swap_data: SwapData::mock_transfer(SwapProvider::NearIntents, "1000", "1", "0xdeposit"),
        });
        let sent = ConfirmState {
            transaction: Some(ConfirmTransaction {
                amount: Ok(TransferAmount {
                    value: 990.into(),
                    network_fee: 10.into(),
                    is_max_amount: true,
                }),
                ..ConfirmTransaction::mock()
            }),
            ..ConfirmState::mock()
        };
        let quoted = ConfirmSession::new(&deposit);
        let priced = ConfirmSession { state: Some(sent), ..quoted.clone() };
        let from = |session: &ConfirmSession| match header(session, None, Currency::USD).header {
            GemTransactionHeader::Swap { from, .. } => from.amount,
            other => panic!("expected a swap header, got {other:?}"),
        };
        let amount = |value: u32| GemAmountSign::None.amount(&value.into(), &Asset::mock_eth(), ValueStyle::Auto);

        assert_eq!(from(&quoted), amount(1_000), "the quoted amount until the fee is known");
        assert_eq!(from(&priced), amount(990), "then the amount that leaves the wallet");
    }

    #[test]
    fn test_an_nft_transfer_carries_its_collectible_rather_than_an_amount() {
        let nft = NFTAsset::mock();
        let header = shown(&GemTransferData::mock(TransactionInputType::TransferNft {
            asset: Asset::mock(),
            nft_asset: nft.clone(),
        }));

        assert_eq!(
            header.header,
            GemTransactionHeader::Nft {
                name: Some(nft.name.clone()),
                image_url: GemImage::NftAsset { asset_id: nft.id.to_string() }.url(),
            }
        );
    }

    #[test]
    fn test_the_head_shows_the_market_value_of_what_it_moves_but_not_of_an_account_change() {
        let asset = Asset::mock();
        let mut state = ConfirmState::mock();
        state.load.metadata.prices = vec![AssetPrice::new(asset.id.clone(), 2.0, 0.0, DateTime::now())];
        let shows_fiat = |input_type: TransactionInputType| {
            let priced = ConfirmSession {
                state: Some(state.clone()),
                ..ConfirmSession::new(&GemTransferData::mock(input_type))
            };
            amount_header(header(&priced, None, Currency::USD)).subtitle.is_some()
        };

        assert!(shows_fiat(TransactionInputType::Transfer { asset: asset.clone() }));
        assert!(shows_fiat(TransactionInputType::mock_payment(asset.clone(), TransferDataExtra::mock())));
        assert!(!shows_fiat(TransactionInputType::Account {
            asset,
            account_type: primitives::AccountDataType::Activate,
        }));
    }

    #[test]
    fn test_a_payment_is_priced_by_its_invoice_in_the_invoice_currency_only() {
        let payment = GemTransferData {
            value: 250_000.into(),
            ..GemTransferData::mock_payment(Asset::mock(), PaymentInvoice::mock())
        };

        let Some(GemRowText {
            text: GemLocalizedText::Number { number: fiat },
            ..
        }) = amount_header(shown(&payment)).subtitle
        else {
            panic!("a payment reads as an amount with its fiat");
        };
        assert!((fiat.value - 0.1).abs() < 1e-9, "the fiat is the invoice price, not the market price: {}", fiat.value);

        assert_eq!(
            amount_header(header(&ConfirmSession::new(&payment), None, Currency::EUR)).subtitle,
            None,
            "another wallet currency falls back to the market price"
        );
    }

    #[test]
    fn test_an_amountless_payment_reserves_its_head_until_the_load_ends() {
        let payment = ConfirmSession::new(&GemTransferData {
            value: GemBigInt::ZERO,
            ..GemTransferData::mock_payment(Asset::mock(), PaymentInvoice::mock())
        });
        let is_reserved = |session: &ConfirmSession| header(session, None, Currency::USD).is_reserved;

        assert!(is_reserved(&payment));
        assert!(!is_reserved(&payment.loaded(ConfirmState::preloaded(GemConfirmLoad::mock()))));
        assert!(!is_reserved(&payment.failed(GemConfirmError::Offline)), "a failed load shows the head");
        assert!(!is_reserved(&ConfirmSession::mock()), "only an amountless payment waits");
    }

    #[test]
    fn test_an_approval_header_names_an_unlimited_amount_and_shows_an_exact_one_in_full() {
        let usdt = Asset::mock_ethereum_usdc();
        let unlimited = GemSimulationValue::new(usdt.clone(), GemApprovalValue::Unlimited);
        let exact = GemSimulationValue::new(usdt.clone(), GemApprovalValue::Exact { value: 1_234_567u32.into() });

        assert_eq!(unlimited.header.title, GemLocalizedText::UnlimitedAsset { symbol: usdt.symbol.clone() });
        assert_eq!(
            exact.header.title,
            GemLocalizedText::Number {
                number: GemFormattedNumber::asset_amount(&1_234_567u32.into(), &usdt, ValueStyle::Full)
            }
        );
    }
}
