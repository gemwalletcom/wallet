use std::collections::BTreeMap;

use crate::{Chain, DateTime, WalletId};
use model_derive::Model;
use serde::{Deserialize, Serialize};
use strum::AsRefStr;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Model)]
#[model(swift = "Equatable, CaseIterable, Sendable")]
#[serde(rename_all = "lowercase")]
pub enum SupportMessageStatus {
    Sending,
    Sent,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Model)]
#[model(swift = "Sendable, Equatable")]
#[serde(rename_all = "camelCase")]
pub struct SupportAgent {
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Model)]
#[model(swift = "Equatable, Sendable")]
#[serde(tag = "type", content = "data", rename_all = "lowercase")]
pub enum SupportMessageSender {
    User,
    Agent(SupportAgent),
}

impl SupportMessageSender {
    pub fn is_user(&self) -> bool {
        match self {
            Self::User => true,
            Self::Agent(_) => false,
        }
    }

    pub fn is_agent(&self) -> bool {
        match self {
            Self::User => false,
            Self::Agent(_) => true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Model)]
#[model(swift = "Sendable, Equatable")]
#[serde(rename_all = "camelCase")]
pub struct SupportMessageImage {
    pub id: String,
    pub url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thumbnail_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_size: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Model)]
#[model(swift = "Sendable, Equatable")]
#[serde(rename_all = "camelCase")]
pub struct SupportMessage {
    pub id: String,
    pub content: String,
    pub sender: SupportMessageSender,
    pub status: SupportMessageStatus,
    pub created_at: DateTime,
    pub images: Vec<SupportMessageImage>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SupportMessageInput {
    pub content: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Model)]
#[model(swift = "Equatable, CaseIterable, Sendable")]
#[serde(rename_all = "lowercase")]
pub enum SupportTypingStatus {
    On,
    Off,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Model)]
#[model(swift = "Sendable, Equatable")]
pub struct SupportTyping {
    pub status: SupportTypingStatus,
    pub agent: SupportAgent,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "data", rename_all = "camelCase")]
pub enum SupportStreamEvent {
    Message(SupportMessage),
    Typing(SupportTyping),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "data", rename_all = "camelCase")]
pub enum SupportAction {
    Typing(SupportTypingStatus),
    LastSeen,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SupportContact {
    pub timezone: String,
    pub current_wallet_id: Option<WalletId>,
    pub nodes: BTreeMap<Chain, SupportNode>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, AsRefStr)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum SupportNode {
    GemEu,
    GemAsia,
    Public,
    Custom,
}
