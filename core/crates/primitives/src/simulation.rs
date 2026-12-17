use std::time::Duration;

use num_bigint::{BigInt, BigUint};
use serde::{Deserialize, Serialize};
use serde_serializers::{deserialize_option_bigint_from_str, serialize_option_bigint};

use crate::{Asset, AssetId, DateTime, Resource, TransactionType};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SimulationInput {
    pub encoded_transaction: String,
    pub signer_address: Option<String>,
}

impl SimulationInput {
    pub fn new(encoded_transaction: impl Into<String>) -> Self {
        Self {
            encoded_transaction: encoded_transaction.into(),
            signer_address: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SimulationSeverity {
    Low,
    Warning,
    Critical,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SimulationWarningApproval {
    pub asset_id: AssetId,
    #[serde(default, serialize_with = "serialize_option_bigint", deserialize_with = "deserialize_option_bigint_from_str")]
    pub value: Option<BigInt>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "content", rename_all = "camelCase")]
pub enum SimulationWarningType {
    TokenApproval(SimulationWarningApproval),
    SuspiciousSpender,
    ExternallyOwnedSpender,
    NftCollectionApproval(AssetId),
    PermitApproval(SimulationWarningApproval),
    PermitBatchApproval(#[serde(serialize_with = "serialize_option_bigint", deserialize_with = "deserialize_option_bigint_from_str")] Option<BigInt>),
    AccountControlChange,
    ValidationError,
}

impl SimulationWarningType {
    fn approval_value(&self) -> Option<&Option<BigInt>> {
        match self {
            Self::TokenApproval(a) | Self::PermitApproval(a) => Some(&a.value),
            Self::PermitBatchApproval(value) => Some(value),
            Self::SuspiciousSpender | Self::ExternallyOwnedSpender | Self::NftCollectionApproval(_) | Self::AccountControlChange | Self::ValidationError => None,
        }
    }

    fn collapse_priority(&self, severity: SimulationSeverity) -> u8 {
        match self {
            _ if severity == SimulationSeverity::Critical => 3,
            Self::ExternallyOwnedSpender => 2,
            _ if self.approval_value().is_some_and(Option::is_none) => 1,
            _ => 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SimulationWarning {
    pub severity: SimulationSeverity,
    pub warning: SimulationWarningType,
    pub message: Option<String>,
}

impl SimulationWarning {
    pub fn new(severity: SimulationSeverity, warning: SimulationWarningType, message: Option<String>) -> Self {
        Self { severity, warning, message }
    }

    pub fn account_control_change() -> Self {
        Self::new(SimulationSeverity::Critical, SimulationWarningType::AccountControlChange, None)
    }

    pub fn validation_error(message: impl Into<String>) -> Self {
        Self::new(SimulationSeverity::Critical, SimulationWarningType::ValidationError, Some(message.into()))
    }

    pub fn execution_error(message: impl Into<String>) -> Self {
        Self::new(SimulationSeverity::Warning, SimulationWarningType::ValidationError, Some(message.into()))
    }

    fn collapse_priority(&self) -> u8 {
        self.warning.collapse_priority(self.severity)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SimulationBalanceChange {
    pub asset_id: AssetId,
    #[serde(serialize_with = "serde_serializers::serialize_bigint", deserialize_with = "serde_serializers::deserialize_bigint_from_str")]
    pub value: BigInt,
    pub decimals: u32,
    pub name: Option<String>,
    pub symbol: Option<String>,
}

impl SimulationBalanceChange {
    pub fn new(asset_id: AssetId, value: BigInt) -> Self {
        Self {
            asset_id,
            value,
            decimals: 0,
            name: None,
            symbol: None,
        }
    }

    pub fn with_asset(self, asset: Asset) -> Self {
        Self {
            name: Some(asset.name),
            symbol: Some(asset.symbol),
            decimals: asset.decimals,
            ..self
        }
    }

    pub fn with_assets(changes: Vec<Self>, assets: Vec<Option<Asset>>) -> Vec<Self> {
        changes
            .into_iter()
            .zip(assets)
            .map(|(change, asset)| match asset {
                Some(asset) => change.with_asset(asset),
                None => change,
            })
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "lowercase")]
pub enum SimulationPayloadValue {
    Text(String),
    Address(String),
    Timestamp(DateTime),
    Duration(Duration),
    Resource(Resource),
    Action(TransactionType),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SimulationPayloadFieldDisplay {
    Primary,
    Secondary,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SimulationPayloadFieldKind {
    Contract,
    Method,
    Token,
    Spender,
    Value,
    Expiration,
    Action,
    Recipient,
    Validator,
    Resource,
    LockTime,
    Custom,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SimulationPayloadField {
    pub kind: SimulationPayloadFieldKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub value: SimulationPayloadValue,
    pub display: SimulationPayloadFieldDisplay,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SimulationHeader {
    pub asset_id: AssetId,
    #[serde(default, serialize_with = "serde_serializers::serialize_option_biguint", deserialize_with = "serde_serializers::deserialize_option_biguint_from_str")]
    pub value: Option<BigUint>,
    pub is_unlimited: bool,
}

impl SimulationHeader {
    fn has_valid_value(&self) -> bool {
        self.is_unlimited || self.value.is_some()
    }
}

impl SimulationPayloadValue {
    pub fn text(value: impl Into<String>) -> Self {
        Self::Text(value.into())
    }

    pub fn address(value: impl Into<String>) -> Self {
        Self::Address(value.into())
    }

    pub fn timestamp(value: impl Into<String>) -> Self {
        let value = value.into();
        let date = match value.parse::<f64>() {
            Ok(seconds) => DateTime::checked_from_timestamp_millis((seconds * 1000.0) as i64),
            Err(_) => DateTime::parse_rfc3339(&value),
        };
        date.map_or(Self::Text(value), Self::Timestamp)
    }

    pub fn unix_timestamp(seconds: u64) -> Self {
        i64::try_from(seconds).ok().and_then(DateTime::checked_from_timestamp).map_or(Self::Text(seconds.to_string()), Self::Timestamp)
    }

    pub fn is_empty(&self) -> bool {
        matches!(self, Self::Text(value) | Self::Address(value) if value.is_empty())
    }

    pub fn as_text(&self) -> Option<&str> {
        match self {
            Self::Text(value) => Some(value),
            Self::Address(_) | Self::Timestamp(_) | Self::Duration(_) | Self::Resource(_) | Self::Action(_) => None,
        }
    }

    pub fn as_address(&self) -> Option<&str> {
        match self {
            Self::Address(value) => Some(value),
            Self::Text(_) | Self::Timestamp(_) | Self::Duration(_) | Self::Resource(_) | Self::Action(_) => None,
        }
    }
}

impl SimulationPayloadField {
    pub fn standard(kind: SimulationPayloadFieldKind, value: SimulationPayloadValue, display: SimulationPayloadFieldDisplay) -> Self {
        debug_assert!(kind != SimulationPayloadFieldKind::Custom);
        Self { kind, label: None, value, display }
    }

    pub fn custom(label: impl Into<String>, value: SimulationPayloadValue, display: SimulationPayloadFieldDisplay) -> Self {
        let label = label.into();
        debug_assert!(!label.is_empty());
        Self {
            kind: SimulationPayloadFieldKind::Custom,
            label: Some(label),
            value,
            display,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SimulationResult {
    pub warnings: Vec<SimulationWarning>,
    pub balance_changes: Vec<SimulationBalanceChange>,
    pub payload: Vec<SimulationPayloadField>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub header: Option<SimulationHeader>,
}

impl SimulationResult {
    pub fn has_critical_warning(&self) -> bool {
        self.warnings.iter().any(|warning| warning.severity == SimulationSeverity::Critical)
    }

    pub fn is_verified(&self) -> bool {
        self.warnings.iter().all(|warning| warning.warning != SimulationWarningType::ValidationError)
    }

    pub fn asset_ids(&self) -> Vec<AssetId> {
        let mut asset_ids = Vec::new();
        for asset_id in self.balance_changes.iter().map(|change| &change.asset_id).chain(self.header.as_ref().map(|header| &header.asset_id)) {
            if !asset_ids.contains(asset_id) {
                asset_ids.push(asset_id.clone());
            }
        }
        asset_ids
    }

    pub fn valid_header(&self) -> Option<&SimulationHeader> {
        self.header.as_ref().filter(|header| header.has_valid_value())
    }

    pub fn new(warnings: Vec<SimulationWarning>, payload: Vec<SimulationPayloadField>) -> Self {
        Self {
            warnings: Self::collapse_warnings(warnings),
            balance_changes: vec![],
            payload: promote_single_secondary_payload_field(payload),
            header: None,
        }
    }

    pub fn prepend_warnings(mut self, warnings: Vec<SimulationWarning>) -> Self {
        self.warnings = Self::collapse_warnings(warnings.into_iter().chain(self.warnings).collect());
        self
    }

    fn collapse_warnings(warnings: Vec<SimulationWarning>) -> Vec<SimulationWarning> {
        let max_priority = warnings.iter().map(SimulationWarning::collapse_priority).max().unwrap_or(0);
        if max_priority > 0
            && let Some(warning) = warnings.iter().find(|warning| warning.collapse_priority() == max_priority).cloned()
        {
            return vec![warning];
        }

        warnings
    }
}

impl Default for SimulationResult {
    fn default() -> Self {
        Self::new(vec![], vec![])
    }
}

pub fn promote_single_secondary_payload_field(payload: Vec<SimulationPayloadField>) -> Vec<SimulationPayloadField> {
    let secondary_count = payload.iter().filter(|field| field.display == SimulationPayloadFieldDisplay::Secondary).count();

    if secondary_count != 1 {
        return payload;
    }

    payload
        .into_iter()
        .map(|field| {
            if field.display == SimulationPayloadFieldDisplay::Secondary {
                SimulationPayloadField {
                    display: SimulationPayloadFieldDisplay::Primary,
                    ..field
                }
            } else {
                field
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use crate::DateTime;
    use num_bigint::{BigInt, BigUint};

    use super::{
        SimulationBalanceChange, SimulationHeader, SimulationPayloadField, SimulationPayloadFieldDisplay, SimulationPayloadFieldKind, SimulationPayloadValue, SimulationResult, SimulationSeverity, SimulationWarning,
        SimulationWarningApproval, SimulationWarningType, promote_single_secondary_payload_field,
    };
    use crate::{AssetId, Chain};

    #[test]
    fn test_payload_value_timestamp() {
        assert_eq!(SimulationPayloadValue::timestamp("1700000000"), SimulationPayloadValue::Timestamp(DateTime::checked_from_timestamp(1_700_000_000).unwrap()));
        assert_eq!(
            SimulationPayloadValue::timestamp("2026-09-01T12:00:00Z"),
            SimulationPayloadValue::Timestamp(DateTime::parse_rfc3339("2026-09-01T12:00:00Z").unwrap())
        );
        assert_eq!(SimulationPayloadValue::timestamp("soon"), SimulationPayloadValue::text("soon"));
        assert_eq!(
            SimulationPayloadValue::unix_timestamp(1_700_000_000),
            SimulationPayloadValue::Timestamp(DateTime::checked_from_timestamp(1_700_000_000).unwrap())
        );
        assert_eq!(SimulationPayloadValue::unix_timestamp(u64::MAX), SimulationPayloadValue::text(u64::MAX.to_string()));
    }

    #[test]
    fn test_an_unlimited_header_decodes_when_the_value_key_is_absent() {
        let header: SimulationHeader = serde_json::from_str(r#"{"assetId":"ethereum","isUnlimited":true}"#).unwrap();

        assert_eq!(header.value, None);
        assert!(header.is_unlimited);
        assert!(header.has_valid_value());
    }

    #[test]
    fn test_has_critical_warning() {
        let warning = SimulationWarning::mock(SimulationWarningType::ValidationError);
        let critical = SimulationWarning {
            severity: SimulationSeverity::Critical,
            ..warning.clone()
        };

        for (warnings, expected) in [(vec![], false), (vec![warning.clone()], false), (vec![critical.clone()], true), (vec![warning, critical], true)] {
            assert_eq!(SimulationResult { warnings, ..SimulationResult::default() }.has_critical_warning(), expected);
        }
    }

    #[test]
    fn test_asset_ids_cover_balance_changes_and_the_header() {
        let changed = AssetId::from_chain(Chain::Ethereum);
        let header = AssetId::from_chain(Chain::Solana);
        let simulation = SimulationResult {
            balance_changes: vec![SimulationBalanceChange::mock(changed.clone(), BigInt::from(1i64), 0), SimulationBalanceChange::mock(changed.clone(), BigInt::from(2i64), 0)],
            header: Some(SimulationHeader {
                asset_id: header.clone(),
                value: Some(BigUint::from(2u32)),
                is_unlimited: false,
            }),
            ..SimulationResult::default()
        };

        assert_eq!(simulation.asset_ids(), vec![changed, header]);
        assert!(SimulationResult::default().asset_ids().is_empty());
    }

    #[test]
    fn test_valid_header_requires_a_readable_value() {
        let header = SimulationHeader {
            asset_id: AssetId::from_chain(Chain::Ethereum),
            value: Some(BigUint::from(1000u32)),
            is_unlimited: false,
        };
        let unlimited = SimulationHeader {
            value: None,
            is_unlimited: true,
            ..header.clone()
        };
        let unreadable = SimulationHeader { value: None, ..header.clone() };

        for (header, expected) in [(header, true), (unlimited, true), (unreadable, false)] {
            assert_eq!(
                SimulationResult {
                    header: Some(header),
                    ..SimulationResult::default()
                }
                .valid_header()
                .is_some(),
                expected
            );
        }
        assert!(SimulationResult::default().valid_header().is_none());
    }

    #[test]
    fn externally_owned_spender_warning_suppresses_secondary_approval_warning() {
        let result = SimulationResult::new(
            vec![
                SimulationWarning::mock(SimulationWarningType::PermitApproval(SimulationWarningApproval::mock(Some(BigInt::from(100))))),
                SimulationWarning::mock(SimulationWarningType::ExternallyOwnedSpender),
            ],
            Vec::<SimulationPayloadField>::new(),
        );

        assert_eq!(result.warnings, vec![SimulationWarning::mock(SimulationWarningType::ExternallyOwnedSpender)]);
    }

    #[test]
    fn critical_validation_warning_suppresses_externally_owned_spender_warning() {
        let result = SimulationResult::new(
            vec![
                SimulationWarning::mock(SimulationWarningType::ExternallyOwnedSpender),
                SimulationWarning::new(SimulationSeverity::Critical, SimulationWarningType::ValidationError, Some("Unable to verify spender is a contract".to_string())),
            ],
            vec![],
        );

        assert_eq!(
            result.warnings,
            vec![SimulationWarning::new(
                SimulationSeverity::Critical,
                SimulationWarningType::ValidationError,
                Some("Unable to verify spender is a contract".to_string()),
            )]
        );
    }

    #[test]
    fn critical_suspicious_spender_warning_survives_a_later_collapse() {
        let suspicious = SimulationWarning::new(SimulationSeverity::Critical, SimulationWarningType::SuspiciousSpender, None);
        let result = SimulationResult::new(vec![suspicious.clone()], vec![]).prepend_warnings(vec![SimulationWarning::mock(SimulationWarningType::ExternallyOwnedSpender)]);

        assert_eq!(result.warnings, vec![suspicious]);
    }

    #[test]
    fn validation_warning_suppresses_secondary_warnings() {
        let result = SimulationResult::new(
            vec![
                SimulationWarning::mock(SimulationWarningType::PermitApproval(SimulationWarningApproval::mock(Some(BigInt::from(100))))),
                SimulationWarning::new(SimulationSeverity::Critical, SimulationWarningType::ValidationError, Some("Unable to verify spender is a contract".to_string())),
            ],
            Vec::<SimulationPayloadField>::new(),
        );

        assert_eq!(
            result.warnings,
            vec![SimulationWarning::new(
                SimulationSeverity::Critical,
                SimulationWarningType::ValidationError,
                Some("Unable to verify spender is a contract".to_string()),
            )]
        );
    }

    #[test]
    fn unlimited_warning_wins_when_present() {
        let result = SimulationResult::new(
            vec![SimulationWarning::mock(SimulationWarningType::PermitApproval(SimulationWarningApproval::mock(None)))],
            Vec::<SimulationPayloadField>::new(),
        );

        assert_eq!(result.warnings, vec![SimulationWarning::mock(SimulationWarningType::PermitApproval(SimulationWarningApproval::mock(None)))]);
    }

    #[test]
    fn unlimited_secondary_warning_suppresses_redundant_token_approval_warning() {
        let result = SimulationResult::new(
            vec![
                SimulationWarning::mock(SimulationWarningType::TokenApproval(SimulationWarningApproval::mock(Some(BigInt::from(1000))))),
                SimulationWarning::mock(SimulationWarningType::TokenApproval(SimulationWarningApproval::mock(None))),
            ],
            Vec::<SimulationPayloadField>::new(),
        );

        assert_eq!(result.warnings, vec![SimulationWarning::mock(SimulationWarningType::TokenApproval(SimulationWarningApproval::mock(None)))]);
    }

    #[test]
    fn single_secondary_payload_field_is_promoted_to_primary() {
        let payload = promote_single_secondary_payload_field(vec![
            SimulationPayloadField::standard(SimulationPayloadFieldKind::Contract, SimulationPayloadValue::address("0x123"), SimulationPayloadFieldDisplay::Primary),
            SimulationPayloadField::standard(SimulationPayloadFieldKind::Value, SimulationPayloadValue::text("Unlimited"), SimulationPayloadFieldDisplay::Secondary),
        ]);

        assert_eq!(payload.len(), 2);
        assert!(payload.iter().all(|field| field.display == SimulationPayloadFieldDisplay::Primary));
    }

    #[test]
    fn multiple_secondary_payload_fields_stay_secondary() {
        let payload = promote_single_secondary_payload_field(vec![
            SimulationPayloadField::standard(SimulationPayloadFieldKind::Contract, SimulationPayloadValue::address("0x123"), SimulationPayloadFieldDisplay::Primary),
            SimulationPayloadField::standard(SimulationPayloadFieldKind::Value, SimulationPayloadValue::text("Unlimited"), SimulationPayloadFieldDisplay::Secondary),
            SimulationPayloadField::custom("expiration", SimulationPayloadValue::timestamp("123"), SimulationPayloadFieldDisplay::Secondary),
        ]);

        assert_eq!(payload[1].display, SimulationPayloadFieldDisplay::Secondary);
        assert_eq!(payload[2].display, SimulationPayloadFieldDisplay::Secondary);
    }
}
