use gem_client::Target;

#[derive(Clone, Debug)]
pub enum IpApiTarget {
    Check,
}

impl Target for IpApiTarget {
    fn path(&self) -> String {
        match self {
            Self::Check => "/".to_string(),
        }
    }
}
