use metrics::{LabelEncoder, LabelSet};
use primitives::NodeStatusState;
use strum::AsRefStr;

use super::NodeLabels;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, AsRefStr)]
#[strum(serialize_all = "snake_case")]
pub(super) enum NodeCheckOutcome {
    InSync,
    OutOfSync,
    Failed,
}

impl From<&NodeStatusState> for NodeCheckOutcome {
    fn from(state: &NodeStatusState) -> Self {
        match state {
            NodeStatusState::Healthy(status) if status.in_sync => Self::InSync,
            NodeStatusState::Healthy(_) => Self::OutOfSync,
            NodeStatusState::Error { .. } => Self::Failed,
        }
    }
}

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub(super) struct NodeCheckLabels {
    pub(super) node: NodeLabels,
    pub(super) outcome: NodeCheckOutcome,
}

impl LabelSet for NodeCheckLabels {
    fn encode(&self, encoder: &mut LabelEncoder<'_>) {
        self.node.encode(encoder);
        encoder.add("outcome", self.outcome.as_ref());
    }
}
