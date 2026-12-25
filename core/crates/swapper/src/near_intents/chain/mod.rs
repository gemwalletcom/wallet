use super::SwapType;
use primitives::Chain;

pub(crate) fn swap_type(from_chain: Chain) -> SwapType {
    match from_chain {
        Chain::HyperCore => SwapType::ExactInput,
        _ => SwapType::FlexInput,
    }
}

pub(crate) fn supports_destination(to_chain: Chain) -> bool {
    to_chain != Chain::HyperCore
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_swap_type() {
        assert_eq!(swap_type(Chain::HyperCore), SwapType::ExactInput);
        assert_eq!(swap_type(Chain::Ethereum), SwapType::FlexInput);
    }

    #[test]
    fn test_supports_destination() {
        assert!(!supports_destination(Chain::HyperCore));
        assert!(supports_destination(Chain::Ethereum));
    }
}
