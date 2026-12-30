use gem_client::Target;

use super::constants::{PATH_CONFIG, PATH_CONTACT_SET_USER, PATH_MESSAGES};

#[derive(Clone, Debug)]
pub enum ChatwootTarget {
    Config,
    SetContact,
    Messages,
}

impl Target for ChatwootTarget {
    fn path(&self) -> String {
        let path = match self {
            Self::Config => PATH_CONFIG,
            Self::SetContact => PATH_CONTACT_SET_USER,
            Self::Messages => PATH_MESSAGES,
        };
        format!("/api/v1/widget/{path}")
    }
}
