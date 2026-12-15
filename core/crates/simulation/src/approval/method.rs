use gem_evm::eip712::EIP712Message;
use strum::{Display, EnumString};

const PERMIT2_DOMAIN_NAME: &str = "Permit2";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Display, EnumString)]
pub(crate) enum ApprovalMethod {
    #[strum(serialize = "approve", to_string = "Approve")]
    Approve,
    #[strum(serialize = "setApprovalForAll", to_string = "Set Approval For All")]
    SetApprovalForAll,
    #[strum(serialize = "Permit")]
    Permit,
    #[strum(serialize = "PermitSingle", to_string = "Permit Single")]
    PermitSingle,
    #[strum(serialize = "PermitBatch", to_string = "Permit Batch")]
    PermitBatch,
}

impl ApprovalMethod {
    pub(crate) fn supports_value_display(&self) -> bool {
        match self {
            Self::Approve | Self::Permit | Self::PermitSingle => true,
            Self::SetApprovalForAll | Self::PermitBatch => false,
        }
    }

    pub(crate) fn from_eip712(message: &EIP712Message) -> Option<Self> {
        if let Ok(method) = message.primary_type.parse::<Self>()
            && method.is_eip712_approval_method()
        {
            return Some(method);
        }

        message.domain.name.as_deref().is_some_and(|name| name.eq_ignore_ascii_case(PERMIT2_DOMAIN_NAME)).then_some(Self::PermitSingle)
    }

    fn is_eip712_approval_method(&self) -> bool {
        match self {
            Self::Permit | Self::PermitSingle | Self::PermitBatch => true,
            Self::Approve | Self::SetApprovalForAll => false,
        }
    }
}
