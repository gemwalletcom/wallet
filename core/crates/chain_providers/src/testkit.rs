use chain_traits::ChainTraits;

use crate::ChainProviders;

impl ChainProviders {
    pub fn mock(provider: impl ChainTraits + 'static) -> Self {
        Self { providers: vec![Box::new(provider)] }
    }
}
