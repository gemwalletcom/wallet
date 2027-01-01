use primitives::{HexError, decode_hex};

pub struct CheckerKeys {
    pub(crate) device: Vec<u8>,
    pub(crate) wallet: Vec<u8>,
}

impl CheckerKeys {
    pub fn new(device: &str, wallet: &str) -> Result<Self, HexError> {
        Ok(Self {
            device: decode_hex(device)?,
            wallet: decode_hex(wallet)?,
        })
    }
}
