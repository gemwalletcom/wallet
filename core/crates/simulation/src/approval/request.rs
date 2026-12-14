use num_bigint::BigInt;
use primitives::unix_seconds;
use primitives::{
    ApprovalData, AssetId, Chain, MONTH, SimulationPayloadField, SimulationPayloadFieldDisplay, SimulationPayloadFieldKind, SimulationPayloadFieldType, SimulationResult, SimulationSeverity, SimulationWarning, SimulationWarningApproval,
    SimulationWarningType,
};
use std::time::Duration;

use super::{method::ApprovalMethod, value::ApprovalValue};
use gem_evm::ethereum_address_checksum;

const EXCESSIVE_EXPIRATION_WINDOW: Duration = MONTH;
pub(crate) const NEVER_EXPIRES: u64 = u64::MAX;

#[derive(Debug, Clone, PartialEq)]
pub struct ApprovalRequest {
    asset_id: AssetId,
    contract_address: String,
    token_address: Option<String>,
    spender_address: String,
    method: ApprovalMethod,
    approval_value: Option<ApprovalValue>,
    display_expiration: Option<u64>,
    warning_expiration: Option<u64>,
}

impl ApprovalRequest {
    pub(crate) fn erc20(chain: Chain, contract_address: &str, spender_address: String, approval_value: String) -> Option<Self> {
        Self::evm(
            chain,
            ApprovalContext {
                contract_address: contract_address.to_string(),
                spender_address,
                token_address: None,
                approval_value: ApprovalValue::from_raw(&approval_value),
                display_expiration: None,
                warning_expiration: None,
                method: ApprovalMethod::Approve,
                token_field: TokenField::AlwaysHide,
            },
        )
    }

    pub(crate) fn nft_collection(chain: Chain, contract_address: &str, spender_address: String) -> Option<Self> {
        Self::evm(
            chain,
            ApprovalContext {
                contract_address: contract_address.to_string(),
                spender_address,
                token_address: None,
                approval_value: None,
                display_expiration: None,
                warning_expiration: None,
                method: ApprovalMethod::SetApprovalForAll,
                token_field: TokenField::AlwaysHide,
            },
        )
    }

    pub(crate) fn permit(chain: Chain, contract_address: String, spender_address: String, approval_value: Option<ApprovalValue>, expiration: Option<u64>, token_address: Option<String>, method: ApprovalMethod) -> Option<Self> {
        Self::evm(
            chain,
            ApprovalContext {
                contract_address,
                spender_address,
                token_address,
                approval_value,
                display_expiration: expiration.filter(|expiration| *expiration != NEVER_EXPIRES),
                warning_expiration: expiration,
                method,
                token_field: TokenField::HideWhenMatchingContract,
            },
        )
    }

    pub(crate) fn permit_batch(chain: Chain, contract_address: String, spender_address: String, approval_value: ApprovalValue, token_address: Option<String>, warning_expiration: Option<u64>) -> Option<Self> {
        Self::evm(
            chain,
            ApprovalContext {
                contract_address,
                spender_address,
                token_address,
                approval_value: Some(approval_value),
                display_expiration: None,
                warning_expiration,
                method: ApprovalMethod::PermitBatch,
                token_field: TokenField::ShowWhenPresent,
            },
        )
    }

    pub fn token_approval(chain: Chain, contract_address: String, approval: ApprovalData, expiration: Option<u64>) -> Self {
        Self::new(
            chain,
            ApprovalContext {
                contract_address,
                spender_address: approval.spender,
                token_address: Some(approval.token),
                approval_value: Some(ApprovalValue::from_value(approval.value)),
                display_expiration: expiration,
                warning_expiration: expiration,
                method: ApprovalMethod::Approve,
                token_field: TokenField::HideWhenMatchingContract,
            },
        )
    }

    fn evm(chain: Chain, context: ApprovalContext) -> Option<Self> {
        Some(Self::new(chain, context.checksummed()?))
    }

    fn new(chain: Chain, context: ApprovalContext) -> Self {
        let asset_address = context.token_address.clone().unwrap_or_else(|| context.contract_address.clone());
        let token_address = match context.token_field {
            TokenField::AlwaysHide => None,
            TokenField::HideWhenMatchingContract if asset_address == context.contract_address => None,
            TokenField::HideWhenMatchingContract | TokenField::ShowWhenPresent => context.token_address,
        };

        Self {
            asset_id: AssetId::from_token(chain, &asset_address),
            contract_address: context.contract_address,
            token_address,
            spender_address: context.spender_address,
            method: context.method,
            approval_value: context.approval_value,
            display_expiration: context.display_expiration,
            warning_expiration: context.warning_expiration,
        }
    }

    pub(crate) fn spender_address(&self) -> &str {
        &self.spender_address
    }

    pub fn review(self, spender_is_externally_owned: bool) -> SimulationResult {
        let warning = if spender_is_externally_owned {
            SimulationWarning::new(SimulationSeverity::Warning, SimulationWarningType::ExternallyOwnedSpender, None)
        } else {
            self.primary_warning()
        };
        let warnings = [Some(warning), self.expiration_warning()].into_iter().flatten().collect();
        self.build_simulation_result(warnings)
    }

    fn build_simulation_result(self, warnings: Vec<SimulationWarning>) -> SimulationResult {
        let mut result = SimulationResult::new(warnings, self.payload());

        if self.method.supports_value_display()
            && let Some(approval_value) = self.approval_value
        {
            result.header = Some(approval_value.to_simulation_header(self.asset_id));
        }

        result
    }

    fn primary_warning(&self) -> SimulationWarning {
        let warning = match self.method {
            ApprovalMethod::Approve => SimulationWarningType::TokenApproval(SimulationWarningApproval {
                asset_id: self.asset_id.clone(),
                value: self.warning_approval_value(),
            }),
            ApprovalMethod::SetApprovalForAll => SimulationWarningType::NftCollectionApproval(self.asset_id.clone()),
            ApprovalMethod::Permit | ApprovalMethod::PermitSingle => SimulationWarningType::PermitApproval(SimulationWarningApproval {
                asset_id: self.asset_id.clone(),
                value: self.warning_approval_value(),
            }),
            ApprovalMethod::PermitBatch => SimulationWarningType::PermitBatchApproval(self.warning_approval_value()),
        };

        SimulationWarning::new(
            match self.method {
                ApprovalMethod::Approve => SimulationSeverity::Low,
                ApprovalMethod::SetApprovalForAll | ApprovalMethod::Permit | ApprovalMethod::PermitSingle | ApprovalMethod::PermitBatch => SimulationSeverity::Warning,
            },
            warning,
            None,
        )
    }

    fn warning_approval_value(&self) -> Option<BigInt> {
        match self.approval_value.as_ref() {
            Some(ApprovalValue::Exact(value)) => Some(BigInt::from(value.clone())),
            Some(ApprovalValue::Unlimited) | None => None,
        }
    }

    fn expiration_warning(&self) -> Option<SimulationWarning> {
        let expiration = self.warning_expiration?;
        let now = unix_seconds().ok()?;
        if expiration <= now.saturating_add(EXCESSIVE_EXPIRATION_WINDOW.as_secs()) {
            return None;
        }

        Some(SimulationWarning::new(SimulationSeverity::Warning, SimulationWarningType::ValidationError, Some("Excessive expiration".to_string())))
    }

    fn payload(&self) -> Vec<SimulationPayloadField> {
        let mut payload = vec![
            SimulationPayloadField::standard(SimulationPayloadFieldKind::Method, self.method.to_string(), SimulationPayloadFieldType::Text, SimulationPayloadFieldDisplay::Primary),
            SimulationPayloadField::standard(SimulationPayloadFieldKind::Contract, &self.contract_address, SimulationPayloadFieldType::Address, SimulationPayloadFieldDisplay::Primary),
            SimulationPayloadField::standard(SimulationPayloadFieldKind::Spender, &self.spender_address, SimulationPayloadFieldType::Address, SimulationPayloadFieldDisplay::Primary),
        ];

        if let Some(token_address) = self.token_address.as_deref() {
            payload.push(SimulationPayloadField::standard(
                SimulationPayloadFieldKind::Token,
                token_address,
                SimulationPayloadFieldType::Address,
                SimulationPayloadFieldDisplay::Primary,
            ));
        }

        if self.method.supports_value_display()
            && let Some(approval_value) = self.approval_value.as_ref()
        {
            payload.push(SimulationPayloadField::standard(
                SimulationPayloadFieldKind::Value,
                approval_value.display_value(),
                SimulationPayloadFieldType::Text,
                SimulationPayloadFieldDisplay::Primary,
            ));
        }

        if let Some(expiration) = self.display_expiration {
            payload.push(SimulationPayloadField::standard(
                SimulationPayloadFieldKind::Expiration,
                expiration.to_string(),
                SimulationPayloadFieldType::Timestamp,
                SimulationPayloadFieldDisplay::Primary,
            ));
        }

        payload
    }
}

#[derive(Debug, Clone)]
struct ApprovalContext {
    contract_address: String,
    spender_address: String,
    token_address: Option<String>,
    approval_value: Option<ApprovalValue>,
    display_expiration: Option<u64>,
    warning_expiration: Option<u64>,
    method: ApprovalMethod,
    token_field: TokenField,
}

impl ApprovalContext {
    fn checksummed(self) -> Option<Self> {
        Some(Self {
            contract_address: ethereum_address_checksum(&self.contract_address).ok()?,
            spender_address: ethereum_address_checksum(&self.spender_address).ok()?,
            token_address: self.token_address.map(|value| ethereum_address_checksum(&value)).transpose().ok()?,
            ..self
        })
    }
}

#[derive(Debug, Clone, Copy)]
enum TokenField {
    AlwaysHide,
    HideWhenMatchingContract,
    ShowWhenPresent,
}
