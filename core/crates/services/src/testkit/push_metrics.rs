use std::sync::Mutex;

use push_notification::GorushNotification;

use crate::notifications::{PushMetrics, PushStatus};

#[derive(Default)]
pub(crate) struct RecordingPushMetrics {
    pushes: Mutex<Vec<(String, PushStatus)>>,
}

impl RecordingPushMetrics {
    pub(crate) fn pushes(&self) -> Vec<(String, PushStatus)> {
        self.pushes.lock().unwrap().clone()
    }
}

impl PushMetrics for RecordingPushMetrics {
    fn record_push(&self, notification: &GorushNotification, status: PushStatus) {
        self.pushes.lock().unwrap().push((notification.device_id.clone(), status));
    }
}
