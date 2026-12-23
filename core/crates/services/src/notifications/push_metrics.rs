use push_notification::{GorushNotification, PushErrorLog};
use strum::{AsRefStr, IntoStaticStr};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, IntoStaticStr)]
#[strum(serialize_all = "snake_case")]
pub enum PushErrorReason {
    InvalidDevice,
    Other,
}

impl From<&PushErrorLog> for PushErrorReason {
    fn from(error: &PushErrorLog) -> Self {
        if error.is_device_invalid() { Self::InvalidDevice } else { Self::Other }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, AsRefStr)]
#[strum(serialize_all = "snake_case")]
pub enum PushStatus {
    Success,
    Error(PushErrorReason),
}

impl PushStatus {
    pub fn reason(&self) -> Option<PushErrorReason> {
        match self {
            Self::Success => None,
            Self::Error(reason) => Some(*reason),
        }
    }
}

pub trait PushMetrics: Send + Sync {
    fn record_push(&self, notification: &GorushNotification, status: PushStatus);
}
