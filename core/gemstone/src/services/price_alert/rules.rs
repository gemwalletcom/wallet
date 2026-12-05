use crate::services::assets::icon::{GemAssetIcon, asset_icon};
use std::cmp::Ordering;
use std::collections::HashMap;

use primitives::{Asset, AssetId, Currency, DateTime, Price, PriceAlert, PriceAlertData, PriceAlertDirection, PriceAlertNotificationType};

use crate::formatted_number::{GemFormattedNumber, GemValueTone};
use crate::models::list::{GemGroup, GemGroupList, GemListItem, GemListSectionFooter, GemListSectionTitle};
use crate::models::placeholder::EMPTY_VALUE;
use crate::models::state::{GemListPhase, GemLoadState};
use crate::percentage::GemPercentageStyle;
use crate::precision::GemCurrencyStyle;
use crate::services::assets::model::{GemAssetItemRow, GemAssetItemTrailing, GemRowText};
use crate::services::collections::stale;
use crate::services::empty_state::{GemEmptyStateKind, empty_state};
use crate::services::localization::GemLocalizedText;

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum GemPriceAlertKind {
    Auto,
    Over,
    Under,
    Increase,
    Decrease,
}

impl GemPriceAlertKind {
    pub fn groups_by_asset(&self) -> bool {
        match self {
            Self::Auto => false,
            Self::Over | Self::Under | Self::Increase | Self::Decrease => true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum GemPriceAlertToggle {
    Enabled,
    Disabled,
}

#[uniffi::export]
impl GemPriceAlertToggle {
    pub fn toggled(&self) -> Self {
        match self {
            Self::Enabled => Self::Disabled,
            Self::Disabled => Self::Enabled,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum GemPriceAlertLabel {
    Over,
    Under,
    IncreasesBy,
    DecreasesBy,
}

#[derive(Debug, Clone, PartialEq)]
pub enum GemPriceAlertText {
    Empty,
    Label { label: GemPriceAlertLabel },
    Number { value: GemFormattedNumber },
}

impl GemPriceAlertText {
    fn localized(self) -> GemLocalizedText {
        match self {
            Self::Empty => GemLocalizedText::Text { text: EMPTY_VALUE.to_string() },
            Self::Label { label } => GemLocalizedText::PriceAlertLabel { label },
            Self::Number { value } => GemLocalizedText::Number { number: value },
        }
    }
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GemPriceAlertRow {
    pub asset_id: AssetId,
    pub kind: GemPriceAlertKind,
    pub direction: Option<PriceAlertDirection>,
    pub row: GemAssetItemRow,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PriceAlertLine {
    pub asset_id: AssetId,
    pub icon: GemAssetIcon,
    pub title: String,
    pub symbol: Option<String>,
    pub kind: GemPriceAlertKind,
    pub direction: Option<PriceAlertDirection>,
    pub prefix: GemPriceAlertText,
    pub suffix: GemPriceAlertText,
}

impl From<PriceAlertLine> for GemPriceAlertRow {
    fn from(line: PriceAlertLine) -> Self {
        let tone = match (line.kind, &line.suffix, &line.direction) {
            (GemPriceAlertKind::Auto, GemPriceAlertText::Number { value }, _) => value.tone,
            (_, _, Some(PriceAlertDirection::Up)) => GemValueTone::Positive,
            (_, _, Some(PriceAlertDirection::Down)) => GemValueTone::Negative,
            (_, _, None) => GemValueTone::Neutral,
        };
        Self {
            asset_id: line.asset_id,
            kind: line.kind,
            direction: line.direction,
            row: GemAssetItemRow {
                icon: line.icon,
                title: line.title,
                title_extra: line.symbol,
                subtitle: Some(GemRowText::neutral(line.prefix.localized())),
                subtitle_extra: Some(GemRowText { text: line.suffix.localized(), tone }),
                trailing: GemAssetItemTrailing::None,
                masks_balance: false,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum GemPriceAlertSectionKind {
    Auto,
    Asset { asset_id: AssetId, name: String },
}

#[derive(Debug, Clone, PartialEq)]
pub struct GemPriceAlertSection {
    pub kind: GemPriceAlertSectionKind,
    pub alert_ids: Vec<String>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct GemPriceAlertItem {
    pub id: String,
    pub data: PriceAlertData,
    pub row: GemPriceAlertRow,
}

impl PartialEq for GemPriceAlertItem {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id && self.row == other.row
    }
}

#[derive(Debug, Clone)]
pub struct GemPriceAlertListSection {
    pub kind: GemPriceAlertSectionKind,
    pub items: Vec<GemPriceAlertItem>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct GemAssetPriceAlerts {
    pub auto_alert: GemPriceAlertToggle,
    pub auto_row: GemPriceAlertRow,
    pub list: GemGroupList,
}

fn text(number: Option<GemFormattedNumber>) -> GemPriceAlertText {
    match number {
        Some(value) => GemPriceAlertText::Number { value },
        None => GemPriceAlertText::Empty,
    }
}

fn label(label: GemPriceAlertLabel) -> GemPriceAlertText {
    GemPriceAlertText::Label { label }
}

pub struct PriceAlertSync {
    pub delete_ids: Vec<String>,
    pub alerts: Vec<PriceAlert>,
}

pub fn reconcile(local: Vec<PriceAlert>, remote: Vec<PriceAlert>) -> PriceAlertSync {
    let delete_ids = stale(local.iter().map(PriceAlert::id), remote.iter().map(PriceAlert::id));
    let local_notified: HashMap<String, Option<DateTime>> = local.iter().map(|alert| (alert.id(), alert.last_notified_at)).collect();
    let alerts = remote.into_iter().filter(|alert| local_notified.get(&alert.id()) != Some(&alert.last_notified_at)).collect();
    PriceAlertSync { delete_ids, alerts }
}

pub fn displayed_price_alert_ids(alerts: Vec<PriceAlert>) -> Vec<String> {
    sorted_price_alerts(alerts.into_iter().filter(PriceAlert::should_display).collect()).iter().map(PriceAlert::id).collect()
}

fn shows_alerted_asset(rank_score: i32) -> bool {
    rank_score >= 0
}

fn price_alert_sections(alerts: Vec<PriceAlertData>) -> Vec<GemPriceAlertSection> {
    let alerts: Vec<PriceAlertData> = alerts.into_iter().filter(|data| shows_alerted_asset(data.rank_score)).collect();
    let names: HashMap<AssetId, String> = alerts.iter().map(|data| (data.price_alert.asset_id.clone(), data.asset.name.clone())).collect();
    let displayed = sorted_price_alerts(alerts.into_iter().map(|data| data.price_alert).filter(PriceAlert::should_display).collect());
    let (auto, grouped): (Vec<PriceAlert>, Vec<PriceAlert>) = displayed.into_iter().partition(|alert| !alert_kind(alert).groups_by_asset());

    let mut assets: Vec<(&String, AssetId, Vec<String>)> = Vec::new();
    for alert in grouped {
        match assets.iter_mut().find(|(_, asset_id, _)| *asset_id == alert.asset_id) {
            Some((_, _, ids)) => ids.push(alert.id()),
            None => {
                if let Some(name) = names.get(&alert.asset_id) {
                    assets.push((name, alert.asset_id.clone(), vec![alert.id()]));
                }
            }
        }
    }
    assets.sort_by(|left, right| left.0.cmp(right.0).then_with(|| left.1.to_string().cmp(&right.1.to_string())));

    let auto = (!auto.is_empty()).then(|| GemPriceAlertSection {
        kind: GemPriceAlertSectionKind::Auto,
        alert_ids: auto.iter().map(PriceAlert::id).collect(),
    });
    auto.into_iter()
        .chain(assets.into_iter().map(|(name, asset_id, alert_ids)| GemPriceAlertSection {
            kind: GemPriceAlertSectionKind::Asset { asset_id, name: name.clone() },
            alert_ids,
        }))
        .collect()
}

pub fn price_alert_list_sections(alerts: Vec<PriceAlertData>, price_currency: Currency) -> Vec<GemPriceAlertListSection> {
    let by_id: HashMap<String, PriceAlertData> = alerts.iter().map(|data| (data.price_alert.id(), data.clone())).collect();
    price_alert_sections(alerts)
        .into_iter()
        .map(|section| GemPriceAlertListSection {
            kind: section.kind,
            items: section
                .alert_ids
                .iter()
                .filter_map(|id| by_id.get(id))
                .map(|data| GemPriceAlertItem {
                    id: data.price_alert.id(),
                    row: price_alert_row(data, price_currency.clone()),
                    data: data.clone(),
                })
                .collect(),
        })
        .collect()
}

pub fn price_alert_list(alerts: Vec<PriceAlertData>, price_currency: Currency, state: GemLoadState) -> GemGroupList {
    let groups: Vec<GemGroup> = price_alert_list_sections(alerts, price_currency)
        .into_iter()
        .map(|section| {
            let items = section.items.into_iter().map(|item| GemListItem::PriceAlert { item }).collect();
            match section.kind {
                GemPriceAlertSectionKind::Auto => GemGroup::with_title("auto".to_string(), None, items).with_footer(GemListSectionFooter::PriceAlertsAuto),
                GemPriceAlertSectionKind::Asset { asset_id, name } => GemGroup::named(asset_id.to_string(), name, items),
            }
        })
        .collect();
    GemGroupList {
        phase: GemListPhase::new(state, !groups.is_empty(), empty_state(GemEmptyStateKind::PriceAlerts)),
        groups,
    }
}

pub fn asset_price_alerts(asset: Asset, price: Option<Price>, alerts: Vec<PriceAlertData>, price_currency: Currency, state: GemLoadState) -> GemAssetPriceAlerts {
    let sections = price_alert_list_sections(alerts, price_currency.clone());
    let auto_alert = match sections.iter().any(|section| section.kind == GemPriceAlertSectionKind::Auto) {
        true => GemPriceAlertToggle::Enabled,
        false => GemPriceAlertToggle::Disabled,
    };
    let alerts: Vec<GemPriceAlertItem> = sections
        .into_iter()
        .filter(|section| matches!(section.kind, GemPriceAlertSectionKind::Asset { .. }))
        .flat_map(|section| section.items)
        .collect();
    let auto = PriceAlertData {
        price_alert: PriceAlert::new_auto(asset.id.clone(), Currency::USD),
        asset,
        price,
        rank_score: 0,
    };
    let phase = GemListPhase::new(state, auto_alert == GemPriceAlertToggle::Enabled || !alerts.is_empty(), empty_state(GemEmptyStateKind::PriceAlerts));
    let groups = (!alerts.is_empty())
        .then(|| GemGroup::new(GemListSectionTitle::Active, alerts.into_iter().map(|item| GemListItem::PriceAlert { item }).collect()))
        .into_iter()
        .collect();
    GemAssetPriceAlerts {
        auto_alert,
        auto_row: price_alert_row(&auto, price_currency),
        list: GemGroupList { groups, phase },
    }
}

pub fn price_alert_toggle(alerts: &[PriceAlert]) -> GemPriceAlertToggle {
    match alerts.iter().any(|alert| alert.notification_type() == PriceAlertNotificationType::Auto) {
        true => GemPriceAlertToggle::Enabled,
        false => GemPriceAlertToggle::Disabled,
    }
}

fn price_alert_row(data: &PriceAlertData, price_currency: Currency) -> GemPriceAlertRow {
    price_alert_line(data, price_currency).into()
}

fn price_alert_line(data: &PriceAlertData, price_currency: Currency) -> PriceAlertLine {
    let PriceAlertData {
        asset, price: market, price_alert: alert, ..
    } = data;
    let current_price = market.map(|price| price.price);
    let price_change_percentage_24h = market.map(|price| price.price_change_percentage_24h);
    let kind = alert_kind(alert);
    let price = alert.price.or(current_price).map(|price| {
        let currency = match alert.price {
            Some(_) => alert.currency.clone(),
            None => price_currency,
        };
        GemFormattedNumber::currency(price, currency, GemCurrencyStyle::Currency)
    });
    let percent = alert.price_percent_change.or(price_change_percentage_24h).map(|percent| GemFormattedNumber::percentage(percent, percent_style(kind)));

    let (prefix, suffix) = match kind {
        GemPriceAlertKind::Auto => (text(price), text(percent)),
        GemPriceAlertKind::Over => (label(GemPriceAlertLabel::Over), text(price)),
        GemPriceAlertKind::Under => (label(GemPriceAlertLabel::Under), text(price)),
        GemPriceAlertKind::Increase => (label(GemPriceAlertLabel::IncreasesBy), text(percent)),
        GemPriceAlertKind::Decrease => (label(GemPriceAlertLabel::DecreasesBy), text(percent)),
    };

    PriceAlertLine {
        asset_id: asset.id.clone(),
        icon: asset_icon(&asset.id),
        title: asset.name.clone(),
        symbol: (asset.name != asset.symbol).then(|| asset.symbol.clone()),
        kind,
        direction: row_direction(alert, current_price, price_change_percentage_24h),
        prefix,
        suffix,
    }
}

fn percent_style(kind: GemPriceAlertKind) -> GemPercentageStyle {
    match kind {
        GemPriceAlertKind::Increase | GemPriceAlertKind::Decrease => GemPercentageStyle::Unsigned,
        GemPriceAlertKind::Auto | GemPriceAlertKind::Over | GemPriceAlertKind::Under => GemPercentageStyle::Signed,
    }
}

fn alert_kind(alert: &PriceAlert) -> GemPriceAlertKind {
    match (alert.notification_type(), alert.price_direction.clone()) {
        (PriceAlertNotificationType::Price, Some(PriceAlertDirection::Up)) => GemPriceAlertKind::Over,
        (PriceAlertNotificationType::Price, Some(PriceAlertDirection::Down)) => GemPriceAlertKind::Under,
        (PriceAlertNotificationType::PricePercentChange, Some(PriceAlertDirection::Up)) => GemPriceAlertKind::Increase,
        (PriceAlertNotificationType::PricePercentChange, Some(PriceAlertDirection::Down)) => GemPriceAlertKind::Decrease,
        (PriceAlertNotificationType::Auto, _) | (_, None) => GemPriceAlertKind::Auto,
    }
}

fn row_direction(alert: &PriceAlert, current_price: Option<f64>, price_change_percentage_24h: Option<f64>) -> Option<PriceAlertDirection> {
    match alert.price_direction.clone() {
        Some(direction) => Some(direction),
        None => match alert.price {
            Some(price) => alert_direction(PriceAlertNotificationType::Price, Some(price), current_price, PriceAlertDirection::Up),
            None => value_direction(price_change_percentage_24h),
        },
    }
}

fn value_direction(value: Option<f64>) -> Option<PriceAlertDirection> {
    let value = value.filter(|value| value.is_finite())?;
    match value.total_cmp(&0.0) {
        Ordering::Greater => Some(PriceAlertDirection::Up),
        Ordering::Less => Some(PriceAlertDirection::Down),
        Ordering::Equal => None,
    }
}

pub fn alert_direction(notification_type: PriceAlertNotificationType, input_value: Option<f64>, current_price: Option<f64>, selected_direction: PriceAlertDirection) -> Option<PriceAlertDirection> {
    let input_value = input_value.filter(|value| is_positive(*value))?;
    match notification_type {
        PriceAlertNotificationType::Price => match input_value.total_cmp(&current_price.filter(|price| is_positive(*price))?) {
            Ordering::Greater => Some(PriceAlertDirection::Up),
            Ordering::Less => Some(PriceAlertDirection::Down),
            Ordering::Equal => None,
        },
        PriceAlertNotificationType::PricePercentChange => Some(selected_direction),
        PriceAlertNotificationType::Auto => None,
    }
}

fn is_positive(value: f64) -> bool {
    value.is_finite() && value > 0.0
}

fn sorted_price_alerts(alerts: Vec<PriceAlert>) -> Vec<PriceAlert> {
    let mut sorted = alerts;
    sorted.sort_by(|left, right| price(right).total_cmp(&price(left)).then(direction(right).cmp(&direction(left))).then(percent(right).total_cmp(&percent(left))));
    sorted
}

fn price(alert: &PriceAlert) -> f64 {
    alert.price.unwrap_or_default()
}

fn percent(alert: &PriceAlert) -> f64 {
    alert.price_percent_change.unwrap_or_default()
}

fn direction(alert: &PriceAlert) -> u8 {
    match alert.price_direction {
        Some(PriceAlertDirection::Up) => 1,
        Some(PriceAlertDirection::Down) => 0,
        None => 0,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_only_an_auto_alert_stands_outside_its_asset_group() {
        assert!(!GemPriceAlertKind::Auto.groups_by_asset());
        assert!(GemPriceAlertKind::Over.groups_by_asset());
        assert!(GemPriceAlertKind::Under.groups_by_asset());
        assert!(GemPriceAlertKind::Increase.groups_by_asset());
        assert!(GemPriceAlertKind::Decrease.groups_by_asset());
    }

    use super::*;
    use crate::services::error::GemServiceError;
    use primitives::{AssetId, Chain, currency::Currency};

    use crate::formatted_number::GemNumberUnit;
    use primitives::Asset;

    #[test]
    fn test_sections_put_auto_alerts_first_and_group_the_rest_by_asset_name() {
        let named = |chain: Chain, name: &str, alert: PriceAlert| PriceAlertData {
            asset: Asset {
                name: name.to_string(),
                ..Asset::from_chain(chain)
            },
            ..PriceAlertData::mock(alert, None, None)
        };
        let solana = AssetId::from_chain(Chain::Solana);
        let bitcoin = AssetId::from_chain(Chain::Bitcoin);
        let notified = PriceAlert {
            last_notified_at: Some(DateTime::now()),
            ..PriceAlert::new_price(bitcoin.clone(), Currency::USD, 90.0, PriceAlertDirection::Down)
        };
        let alerts = vec![
            named(Chain::Solana, "Solana", PriceAlert::new_price(solana.clone(), Currency::USD, 200.0, PriceAlertDirection::Up)),
            named(Chain::Bitcoin, "Bitcoin", PriceAlert::new_auto(bitcoin.clone(), Currency::USD)),
            named(Chain::Bitcoin, "Bitcoin", PriceAlert::new_price(bitcoin.clone(), Currency::USD, 100.0, PriceAlertDirection::Up)),
            named(Chain::Bitcoin, "Bitcoin", PriceAlert::new_price(bitcoin.clone(), Currency::USD, 120.0, PriceAlertDirection::Up)),
            named(Chain::Bitcoin, "Bitcoin", notified),
            named(Chain::Solana, "Solana", PriceAlert::new_auto(solana.clone(), Currency::USD)),
        ];

        let sections = price_alert_sections(alerts);

        assert_eq!(
            sections,
            vec![
                GemPriceAlertSection {
                    kind: GemPriceAlertSectionKind::Auto,
                    alert_ids: vec![PriceAlert::new_auto(bitcoin.clone(), Currency::USD).id(), PriceAlert::new_auto(solana.clone(), Currency::USD).id(),],
                },
                GemPriceAlertSection {
                    kind: GemPriceAlertSectionKind::Asset {
                        asset_id: bitcoin.clone(),
                        name: "Bitcoin".to_string(),
                    },
                    alert_ids: vec![
                        PriceAlert::new_price(bitcoin.clone(), Currency::USD, 120.0, PriceAlertDirection::Up).id(),
                        PriceAlert::new_price(bitcoin, Currency::USD, 100.0, PriceAlertDirection::Up).id(),
                    ],
                },
                GemPriceAlertSection {
                    kind: GemPriceAlertSectionKind::Asset {
                        asset_id: solana.clone(),
                        name: "Solana".to_string(),
                    },
                    alert_ids: vec![PriceAlert::new_price(solana, Currency::USD, 200.0, PriceAlertDirection::Up).id()],
                },
            ]
        );
    }

    #[test]
    fn test_list_sections_carry_each_alert_with_its_row_in_section_order() {
        let bitcoin = AssetId::from_chain(Chain::Bitcoin);
        let auto = PriceAlertData::mock(PriceAlert::new_auto(bitcoin.clone(), Currency::USD), None, None);
        let over = PriceAlertData::mock(PriceAlert::new_price(bitcoin, Currency::USD, 100.0, PriceAlertDirection::Up), None, None);

        let sections = price_alert_list_sections(vec![over.clone(), auto.clone()], Currency::USD);

        assert_eq!(sections.len(), 2);
        assert_eq!(sections[0].kind, GemPriceAlertSectionKind::Auto);
        let items = |index: usize| sections[index].items.iter().map(|item| (item.data.price_alert.id(), item.row.clone())).collect::<Vec<_>>();
        assert_eq!(items(0), vec![(auto.price_alert.id(), price_alert_row(&auto, Currency::USD))]);
        assert_eq!(items(1), vec![(over.price_alert.id(), price_alert_row(&over, Currency::USD))]);
    }

    #[test]
    fn test_an_asset_screen_reads_its_toggle_rows_and_empty_state_from_one_record() {
        let bitcoin = AssetId::from_chain(Chain::Bitcoin);
        let asset = Asset::from_chain(Chain::Bitcoin);
        let auto = PriceAlertData::mock(PriceAlert::new_auto(bitcoin.clone(), Currency::USD), None, None);
        let over = PriceAlertData::mock(PriceAlert::new_price(bitcoin, Currency::USD, 100.0, PriceAlertDirection::Up), None, None);

        let failed = || GemLoadState::Error {
            error: GemServiceError::Gateway { msg: "offline".to_string() },
        };
        let both = asset_price_alerts(asset.clone(), None, vec![over.clone(), auto.clone()], Currency::USD, failed());
        assert_eq!(both.auto_alert, GemPriceAlertToggle::Enabled);
        let ids = |list: &GemGroupList| {
            list.groups
                .iter()
                .flat_map(|group| &group.items)
                .filter_map(|item| match item {
                    GemListItem::PriceAlert { item } => Some(item.id.clone()),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(&both.list), vec![over.price_alert.id()], "the auto alert is the toggle, not a row");
        assert_eq!(both.list.groups[0].title, Some(GemLocalizedText::SectionTitle { title: GemListSectionTitle::Active }));
        assert_eq!(both.list.phase, GemListPhase::Rows, "stored alerts hide a failed sync");
        assert_eq!(both.auto_row.kind, GemPriceAlertKind::Auto);

        let auto_only = asset_price_alerts(asset.clone(), None, vec![auto], Currency::USD, failed());
        assert_eq!(auto_only.list.phase, GemListPhase::Rows, "an enabled auto alert is something to show");
        assert!(auto_only.list.groups.is_empty(), "no alert rows means no Active group");

        let none = asset_price_alerts(asset.clone(), None, vec![], Currency::USD, GemLoadState::Data);
        assert_eq!(none.auto_alert, GemPriceAlertToggle::Disabled);
        assert_eq!(
            none.list.phase,
            GemListPhase::Empty {
                state: empty_state(GemEmptyStateKind::PriceAlerts)
            }
        );
        assert!(matches!(asset_price_alerts(asset, None, vec![], Currency::USD, failed()).list.phase, GemListPhase::Error { .. }));
    }

    #[test]
    fn test_the_alert_list_groups_auto_alerts_under_their_footer_and_the_rest_under_each_asset() {
        let bitcoin = AssetId::from_chain(Chain::Bitcoin);
        let auto = PriceAlertData::mock(PriceAlert::new_auto(bitcoin.clone(), Currency::USD), None, None);
        let over = PriceAlertData::mock(PriceAlert::new_price(bitcoin.clone(), Currency::USD, 100.0, PriceAlertDirection::Up), None, None);

        let list = price_alert_list(vec![over.clone(), auto.clone()], Currency::USD, GemLoadState::Data);
        let summary = list.groups.iter().map(|group| (group.id.clone(), group.title.is_some(), group.footer, group.items.len())).collect::<Vec<_>>();

        assert_eq!(
            summary,
            vec![(Some("auto".to_string()), false, GemListSectionFooter::PriceAlertsAuto, 1), (Some(bitcoin.to_string()), true, GemListSectionFooter::None, 1)]
        );
        assert_eq!(
            list.groups[0].items,
            vec![GemListItem::PriceAlert {
                item: GemPriceAlertItem {
                    id: auto.price_alert.id(),
                    row: price_alert_row(&auto, Currency::USD),
                    data: auto
                }
            }]
        );
    }

    #[test]
    fn test_the_alert_list_shows_its_rows_before_a_failed_sync_and_its_empty_state_without() {
        let bitcoin = AssetId::from_chain(Chain::Bitcoin);
        let over = PriceAlertData::mock(PriceAlert::new_price(bitcoin, Currency::USD, 100.0, PriceAlertDirection::Up), None, None);
        let failed = || GemLoadState::Error {
            error: GemServiceError::Gateway { msg: "offline".to_string() },
        };

        let listed = price_alert_list(vec![over], Currency::USD, failed());
        assert_eq!((listed.groups.len(), listed.phase), (1, GemListPhase::Rows));
        assert!(matches!(price_alert_list(vec![], Currency::USD, failed()).phase, GemListPhase::Error { .. }));
        assert_eq!(
            price_alert_list(vec![], Currency::USD, GemLoadState::Loading).phase,
            GemListPhase::Empty {
                state: empty_state(GemEmptyStateKind::PriceAlerts)
            }
        );
    }

    #[test]
    fn test_sections_leave_out_an_empty_auto_group() {
        let bitcoin = AssetId::from_chain(Chain::Bitcoin);
        let alert = PriceAlert::new_price(bitcoin.clone(), Currency::USD, 100.0, PriceAlertDirection::Up);

        let sections = price_alert_sections(vec![PriceAlertData::mock(alert.clone(), None, None)]);

        assert_eq!(
            sections,
            vec![GemPriceAlertSection {
                kind: GemPriceAlertSectionKind::Asset {
                    asset_id: bitcoin,
                    name: "Bitcoin".to_string(),
                },
                alert_ids: vec![alert.id()],
            }]
        );
    }

    #[test]
    fn test_the_row_reads_the_label_then_the_target_in_the_alert_direction() {
        let asset = Asset::from_chain(Chain::Bitcoin);
        let over = PriceAlert::new_price(asset.id.clone(), Currency::USD, 120.0, PriceAlertDirection::Up);
        let row = price_alert_row(&PriceAlertData::mock(over, Some(100.0), None), Currency::USD).row;

        assert_eq!((row.title.as_str(), row.trailing), (asset.name.as_str(), GemAssetItemTrailing::None));
        assert_eq!(row.subtitle, Some(GemRowText::neutral(GemLocalizedText::PriceAlertLabel { label: GemPriceAlertLabel::Over })));
        assert_eq!(
            row.subtitle_extra,
            Some(GemRowText {
                text: GemLocalizedText::Number {
                    number: GemFormattedNumber::currency(120.0, Currency::USD, GemCurrencyStyle::Currency)
                },
                tone: GemValueTone::Positive,
            }),
            "the target takes the colour of the direction it waits for"
        );
    }

    #[test]
    fn test_an_automatic_alert_colors_the_day_change_as_the_asset_screen_does() {
        let asset = Asset::from_chain(Chain::Bitcoin);
        let change_tone = |price: Option<f64>, change: f64| {
            let alert = PriceAlert {
                price,
                ..PriceAlert::new_auto(asset.id.clone(), Currency::USD)
            };
            price_alert_row(&PriceAlertData::mock(alert, Some(100.0), Some(change)), Currency::USD).row.subtitle_extra.map(|text| text.tone)
        };

        assert_eq!(change_tone(Some(120.0), -2.0), Some(GemValueTone::Negative), "a fall reads red even while the alert waits for a rise");
        assert_eq!(change_tone(None, 2.0), Some(GemValueTone::Positive));
        assert_eq!(
            change_tone(None, -0.003),
            Some(GemFormattedNumber::percentage(-0.003, GemPercentageStyle::Signed).tone),
            "a change that rounds to zero has the asset screen's colour"
        );
    }

    #[test]
    fn test_the_row_leaves_out_a_symbol_that_repeats_the_name() {
        let named = |name: &str, symbol: &str| PriceAlertData {
            asset: Asset {
                name: name.to_string(),
                symbol: symbol.to_string(),
                ..Asset::from_chain(Chain::Bitcoin)
            },
            ..PriceAlertData::mock(PriceAlert::mock(Chain::Bitcoin, None), None, None)
        };

        assert_eq!(price_alert_line(&named("Lido Staked ETH", "stETH"), Currency::USD).symbol.as_deref(), Some("stETH"));
        assert_eq!(price_alert_line(&named("USDC", "USDC"), Currency::USD).symbol, None);
    }

    #[test]
    fn test_each_kind_names_which_slot_holds_the_price_and_which_the_percent() {
        let asset = Asset::from_chain(Chain::Bitcoin);
        let asset_id = asset.id;
        let row = |alert: PriceAlert| price_alert_line(&PriceAlertData::mock(alert, Some(100.0), Some(-2.0)), Currency::USD);
        let is_price = |text: &GemPriceAlertText| matches!(text, GemPriceAlertText::Number { value } if matches!(value.unit, GemNumberUnit::Currency { .. }));
        let is_percent = |text: &GemPriceAlertText| matches!(text, GemPriceAlertText::Number { value } if matches!(value.unit, GemNumberUnit::Percent));

        let auto = row(PriceAlert::new_auto(asset_id.clone(), Currency::USD));
        assert!(is_price(&auto.prefix), "an auto alert leads with the price");
        assert!(is_percent(&auto.suffix), "and follows with the day's change");

        for (direction, label) in [(PriceAlertDirection::Up, GemPriceAlertLabel::Over), (PriceAlertDirection::Down, GemPriceAlertLabel::Under)] {
            let priced = row(PriceAlert::new_price(asset_id.clone(), Currency::USD, 120.0, direction));
            assert_eq!(priced.prefix, GemPriceAlertText::Label { label });
            assert!(is_price(&priced.suffix), "a price alert shows the target it waits for");
        }

        for (direction, label) in [(PriceAlertDirection::Up, GemPriceAlertLabel::IncreasesBy), (PriceAlertDirection::Down, GemPriceAlertLabel::DecreasesBy)] {
            let percent = row(PriceAlert::new_price_percent(asset_id.clone(), Currency::USD, 5.0, direction));
            assert_eq!(percent.prefix, GemPriceAlertText::Label { label });
            assert!(is_percent(&percent.suffix), "a percent alert shows its own target");
        }
    }

    #[test]
    fn test_the_row_picks_the_percent_style_from_the_kind_not_from_the_stored_percent() {
        let asset = Asset::from_chain(Chain::Bitcoin);
        let asset_id = asset.id;
        let directed = PriceAlert::new_price_percent(asset_id, Currency::USD, 5.0, PriceAlertDirection::Up);
        assert_eq!(
            price_alert_line(&PriceAlertData::mock(directed.clone(), Some(100.0), None), Currency::USD).suffix,
            GemPriceAlertText::Number {
                value: GemFormattedNumber::percentage(5.0, GemPercentageStyle::Unsigned)
            }
        );

        let undirected = PriceAlert { price_direction: None, ..directed };
        let row = price_alert_line(&PriceAlertData::mock(undirected, Some(100.0), None), Currency::USD);
        assert_eq!(row.kind, GemPriceAlertKind::Auto);
        assert_eq!(
            row.suffix,
            GemPriceAlertText::Number {
                value: GemFormattedNumber::percentage(5.0, GemPercentageStyle::Signed)
            },
            "a stored percent with no direction still reads as the day's change"
        );
    }

    #[test]
    fn test_price_alert_row_names_the_kind_and_the_direction_it_shows() {
        let asset = Asset::from_chain(Chain::Bitcoin);
        let asset_id = asset.id.clone();
        let auto = PriceAlert::new_auto(asset_id.clone(), Currency::USD);
        assert_eq!(
            price_alert_line(&PriceAlertData::mock(auto.clone(), Some(100.0), Some(-2.0)), Currency::EUR),
            PriceAlertLine {
                asset_id: asset.id.clone(),
                icon: asset_icon(&asset.id),
                title: asset.name.clone(),
                symbol: Some(asset.symbol.clone()),
                kind: GemPriceAlertKind::Auto,
                prefix: GemPriceAlertText::Number {
                    value: GemFormattedNumber::currency(100.0, Currency::EUR, GemCurrencyStyle::Currency)
                },
                suffix: GemPriceAlertText::Number {
                    value: GemFormattedNumber::percentage(-2.0, GemPercentageStyle::Signed)
                },
                direction: Some(PriceAlertDirection::Down),
            }
        );
        assert_eq!(price_alert_line(&PriceAlertData::mock(auto.clone(), Some(100.0), None), Currency::USD).direction, None, "no change is neutral");

        let over = PriceAlert::new_price(asset_id.clone(), Currency::USD, 120.0, PriceAlertDirection::Up);
        assert_eq!(
            price_alert_line(&PriceAlertData::mock(over, Some(100.0), Some(-2.0)), Currency::EUR),
            PriceAlertLine {
                asset_id: asset.id.clone(),
                icon: asset_icon(&asset.id),
                title: asset.name.clone(),
                symbol: Some(asset.symbol.clone()),
                kind: GemPriceAlertKind::Over,
                prefix: GemPriceAlertText::Label { label: GemPriceAlertLabel::Over },
                suffix: GemPriceAlertText::Number {
                    value: GemFormattedNumber::currency(120.0, Currency::USD, GemCurrencyStyle::Currency)
                },
                direction: Some(PriceAlertDirection::Up),
            },
            "the alert's own direction wins over the day's change"
        );

        let increase = PriceAlert::new_price_percent(asset_id.clone(), Currency::USD, 5.0, PriceAlertDirection::Up);
        let increase_row = price_alert_line(&PriceAlertData::mock(increase, Some(100.0), None), Currency::USD);
        assert_eq!(increase_row.kind, GemPriceAlertKind::Increase);
        assert_eq!(
            (increase_row.prefix, increase_row.suffix),
            (
                GemPriceAlertText::Label { label: GemPriceAlertLabel::IncreasesBy },
                GemPriceAlertText::Number {
                    value: GemFormattedNumber::percentage(5.0, GemPercentageStyle::Unsigned)
                }
            ),
            "a percent alert prices off the market and shows its own target"
        );

        let under = PriceAlert::new_price(asset_id.clone(), Currency::USD, 80.0, PriceAlertDirection::Down);
        assert_eq!(
            price_alert_line(&PriceAlertData::mock(under, Some(100.0), Some(2.0)), Currency::USD),
            PriceAlertLine {
                asset_id: asset.id.clone(),
                icon: asset_icon(&asset.id),
                title: asset.name.clone(),
                symbol: Some(asset.symbol.clone()),
                kind: GemPriceAlertKind::Under,
                prefix: GemPriceAlertText::Label { label: GemPriceAlertLabel::Under },
                suffix: GemPriceAlertText::Number {
                    value: GemFormattedNumber::currency(80.0, Currency::USD, GemCurrencyStyle::Currency)
                },
                direction: Some(PriceAlertDirection::Down),
            }
        );

        let decrease = PriceAlert::new_price_percent(asset_id, Currency::USD, 5.0, PriceAlertDirection::Down);
        assert_eq!(price_alert_line(&PriceAlertData::mock(decrease, Some(100.0), None), Currency::USD).kind, GemPriceAlertKind::Decrease);

        assert_eq!(
            price_alert_line(&PriceAlertData::mock(auto.clone(), None, None), Currency::USD).direction,
            None,
            "an alert with no price to compare shows no direction"
        );

        let priced = PriceAlert { price: Some(120.0), ..auto };
        assert_eq!(
            price_alert_line(&PriceAlertData::mock(priced, Some(100.0), Some(-2.0)), Currency::USD),
            PriceAlertLine {
                asset_id: asset.id.clone(),
                icon: asset_icon(&asset.id),
                title: asset.name.clone(),
                symbol: Some(asset.symbol.clone()),
                kind: GemPriceAlertKind::Auto,
                prefix: GemPriceAlertText::Number {
                    value: GemFormattedNumber::currency(120.0, Currency::USD, GemCurrencyStyle::Currency)
                },
                suffix: GemPriceAlertText::Number {
                    value: GemFormattedNumber::percentage(-2.0, GemPercentageStyle::Signed)
                },
                direction: Some(PriceAlertDirection::Up),
            },
            "a target without a direction points at the price it waits for"
        );
    }

    #[test]
    fn test_reconcile_deletes_stale_and_keeps_changed_alerts() {
        let local = vec![
            PriceAlert::mock(Chain::Bitcoin, Some(1.0)),
            PriceAlert {
                last_notified_at: Some(DateTime::from_timestamp(10)),
                ..PriceAlert::mock(Chain::Bitcoin, Some(2.0))
            },
            PriceAlert::mock(Chain::Bitcoin, Some(3.0)),
        ];
        let remote = vec![
            PriceAlert::mock(Chain::Bitcoin, Some(1.0)),
            PriceAlert {
                last_notified_at: Some(DateTime::from_timestamp(20)),
                ..PriceAlert::mock(Chain::Bitcoin, Some(2.0))
            },
            PriceAlert::mock(Chain::Bitcoin, Some(4.0)),
        ];

        let sync = reconcile(local, remote);

        assert_eq!(sync.delete_ids, vec![PriceAlert::mock(Chain::Bitcoin, Some(3.0)).id()]);
        assert_eq!(sync.alerts.iter().map(|alert| alert.price).collect::<Vec<_>>(), vec![Some(2.0), Some(4.0)]);
    }

    #[test]
    fn test_displayed_price_alert_ids_drops_notified_alerts_and_sorts_by_price_then_direction_then_percent() {
        let asset_id = AssetId::from_chain(Chain::Ethereum);
        let high = PriceAlert::new_price(asset_id.clone(), Currency::USD, 3000.0, PriceAlertDirection::Down);
        let low_up = PriceAlert::new_price(asset_id.clone(), Currency::USD, 100.0, PriceAlertDirection::Up);
        let low_down = PriceAlert::new_price(asset_id.clone(), Currency::USD, 100.0, PriceAlertDirection::Down);
        let percent = PriceAlert::new_price_percent(asset_id.clone(), Currency::USD, 5.0, PriceAlertDirection::Up);
        let auto = PriceAlert::new_auto(asset_id.clone(), Currency::USD);
        let mut notified = PriceAlert::new_price(asset_id, Currency::USD, 5000.0, PriceAlertDirection::Up);
        notified.last_notified_at = Some(DateTime::from_timestamp(10));
        let mut notified_auto = PriceAlert::new_auto(AssetId::from_chain(Chain::Bitcoin), Currency::USD);
        notified_auto.last_notified_at = Some(DateTime::from_timestamp(10));

        let displayed = displayed_price_alert_ids(vec![percent.clone(), notified.clone(), low_down.clone(), auto.clone(), high.clone(), notified_auto.clone(), low_up.clone()]);

        assert_eq!(displayed, vec![high.id(), low_up.id(), low_down.id(), percent.id(), auto.id(), notified_auto.id()]);
        assert!(!displayed.contains(&notified.id()));
    }

    #[test]
    fn test_alert_direction() {
        let up = Some(PriceAlertDirection::Up);
        let down = Some(PriceAlertDirection::Down);

        assert_eq!(alert_direction(PriceAlertNotificationType::Price, Some(200.0), Some(150.0), PriceAlertDirection::Up), up);
        assert_eq!(alert_direction(PriceAlertNotificationType::Price, Some(100.0), Some(150.0), PriceAlertDirection::Up), down);
        assert_eq!(alert_direction(PriceAlertNotificationType::Price, Some(150.0), Some(150.0), PriceAlertDirection::Up), None);

        assert_eq!(alert_direction(PriceAlertNotificationType::Price, Some(200.0), None, PriceAlertDirection::Up), None);
        assert_eq!(alert_direction(PriceAlertNotificationType::Price, Some(200.0), Some(0.0), PriceAlertDirection::Up), None);
        assert_eq!(alert_direction(PriceAlertNotificationType::Price, Some(200.0), Some(-1.0), PriceAlertDirection::Up), None);

        assert_eq!(alert_direction(PriceAlertNotificationType::Price, Some(-200.0), Some(150.0), PriceAlertDirection::Up), None);
        assert_eq!(alert_direction(PriceAlertNotificationType::Price, Some(0.0), Some(150.0), PriceAlertDirection::Up), None);
        assert_eq!(alert_direction(PriceAlertNotificationType::Price, None, Some(150.0), PriceAlertDirection::Up), None);
        assert_eq!(alert_direction(PriceAlertNotificationType::Price, Some(f64::NAN), Some(150.0), PriceAlertDirection::Up), None);

        assert_eq!(alert_direction(PriceAlertNotificationType::PricePercentChange, Some(5.0), None, PriceAlertDirection::Down), down);
        assert_eq!(alert_direction(PriceAlertNotificationType::PricePercentChange, Some(5.0), Some(150.0), PriceAlertDirection::Up), up);
        assert_eq!(alert_direction(PriceAlertNotificationType::PricePercentChange, Some(-5.0), Some(150.0), PriceAlertDirection::Up), None);

        assert_eq!(alert_direction(PriceAlertNotificationType::Auto, Some(5.0), Some(150.0), PriceAlertDirection::Up), None);
    }

    #[test]
    fn test_an_alert_on_a_spam_ranked_asset_is_not_listed() {
        let alert = |rank_score| PriceAlertData {
            rank_score,
            ..PriceAlertData::mock(PriceAlert::mock(Chain::Bitcoin, None), Some(1.0), None)
        };

        assert!(price_alert_sections(vec![alert(-1)]).is_empty(), "an alert on a spam-ranked asset is not listed");
        assert!(!price_alert_sections(vec![alert(0)]).is_empty());
        assert!(!price_alert_sections(vec![alert(20)]).is_empty());
    }
}
