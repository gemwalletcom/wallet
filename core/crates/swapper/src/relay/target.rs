use gem_client::Target;

#[derive(Clone, Debug)]
pub enum RelayTarget {
    Quote,
    Request { term: String },
    Requests { user: String, origin_chain_id: u64 },
    Chains,
}

impl Target for RelayTarget {
    fn path(&self) -> String {
        match self {
            Self::Quote => "/quote/v3".to_string(),
            Self::Request { term } => format!("/requests/v3?term={term}&includePendingRequests=true"),
            Self::Requests { user, origin_chain_id } => format!("/requests/v3?user={user}&originChainId={origin_chain_id}&includePendingRequests=true"),
            Self::Chains => "/chains".to_string(),
        }
    }
}
