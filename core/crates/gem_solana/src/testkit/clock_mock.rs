use gem_encoding::{borsh::BorshDeserialize, decode_base64};

use crate::{models::Clock, testkit::TEST_CLOCK_DATA};

impl Clock {
    pub fn mock() -> Self {
        Clock::try_from_slice(&decode_base64(TEST_CLOCK_DATA).unwrap()).unwrap()
    }
}
