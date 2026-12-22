use primitives::{DateTime, Device};

use crate::DeviceRecord;

impl DeviceRecord {
    pub fn mock() -> Self {
        Self {
            id: 1,
            device: Device::mock(),
            created_at: DateTime::from_timestamp(0),
        }
    }
}
