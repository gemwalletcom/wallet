use push_notification::GorushNotification;
use strum::AsRefStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, AsRefStr)]
#[strum(serialize_all = "snake_case")]
pub enum PushStatus {
    Success,
    Error,
}

pub trait PushMetrics: Send + Sync {
    fn record_push(&self, notification: &GorushNotification, status: PushStatus);
}
