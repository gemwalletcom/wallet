use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Owner {
    #[serde(rename = "AddressOwner")]
    pub address_owner: Option<String>,
}

impl Owner {
    pub fn get_address_owner(&self) -> Option<String> {
        self.address_owner.clone()
    }
}
