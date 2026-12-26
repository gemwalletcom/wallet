use num_bigint::BigUint;
use primitives::OptionStringExt;
use serde::Deserialize;
use serde_json::Value;

use super::{TlbAddress, TlbVarUint};

const TLB_NOTHING: &str = "nothing_from_maybe";

#[derive(Deserialize)]
#[serde(tag = "@type", rename_all = "snake_case")]
pub(crate) enum MessageBody {
    JettonTransfer {
        amount: TlbVarUint,
        destination: TlbAddress,
        forward_payload: TlbCell,
    },
    PtonTonTransfer {
        ton_amount: TlbCoins,
        forward_payload: TlbCell,
    },
    DedustSwap {
        amount: TlbCoins,
        #[serde(rename = "@0")]
        step: DedustStep,
    },
}

#[derive(Deserialize)]
#[serde(tag = "@type", rename_all = "snake_case")]
enum ForwardPayload {
    TextComment {
        text: String,
    },
    DedustSwap {
        #[serde(rename = "@0")]
        step: DedustStep,
    },
    #[serde(rename = "stonfi_swap_forward_payload")]
    StonfiV1Swap {
        min_out: TlbVarUint,
    },
    #[serde(rename = "stonfi_swap_v2_forward_payload")]
    StonfiV2Swap {
        #[serde(rename = "@0")]
        swap: StonfiSwapBody,
    },
}

#[derive(Deserialize)]
pub(crate) struct TlbCoins {
    amount: TlbVarUint,
}

#[derive(Deserialize)]
struct TlbMaybe {
    #[serde(rename = "@type")]
    body_type: String,
}

#[derive(Deserialize)]
pub(crate) struct TlbCell {
    value: Value,
}

#[derive(Deserialize)]
pub(crate) struct DedustStep {
    params: DedustStepParams,
}

#[derive(Deserialize)]
struct DedustStepParams {
    limit: TlbCoins,
    next: TlbMaybe,
}

#[derive(Deserialize)]
struct StonfiSwapBody {
    min_out: TlbVarUint,
    custom_payload: TlbMaybe,
}

pub(crate) struct SwapRequest {
    pub value: BigUint,
    pub min_out: BigUint,
    pub is_multi_hop: bool,
}

impl MessageBody {
    pub fn swap_request(self) -> Option<SwapRequest> {
        let (value, payload) = match self {
            Self::DedustSwap { amount, step } => (amount.amount, ForwardPayload::DedustSwap { step }),
            Self::PtonTonTransfer { ton_amount, forward_payload } => (ton_amount.amount, forward_payload.decode()?),
            Self::JettonTransfer { amount, forward_payload, .. } => (amount, forward_payload.decode()?),
        };
        let (min_out, next_hop) = match payload {
            ForwardPayload::TextComment { .. } => return None,
            ForwardPayload::DedustSwap { step } => (step.params.limit.amount, Some(step.params.next)),
            ForwardPayload::StonfiV1Swap { min_out } => (min_out, None),
            ForwardPayload::StonfiV2Swap { swap } => (swap.min_out, Some(swap.custom_payload)),
        };
        Some(SwapRequest {
            value: value.value,
            min_out: min_out.value,
            is_multi_hop: next_hop.is_some_and(|hop| hop.body_type != TLB_NOTHING),
        })
    }
}

impl TlbCell {
    fn decode(&self) -> Option<ForwardPayload> {
        ForwardPayload::deserialize(self.value.get("cell_reference").unwrap_or(&self.value)).ok()
    }

    pub fn comment(&self) -> Option<String> {
        match self.decode()? {
            ForwardPayload::TextComment { text } => Some(text).non_empty(),
            ForwardPayload::DedustSwap { .. } | ForwardPayload::StonfiV1Swap { .. } | ForwardPayload::StonfiV2Swap { .. } => None,
        }
    }
}
