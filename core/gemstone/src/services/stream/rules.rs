use std::collections::HashSet;

use primitives::AssetId;

pub fn new_asset_ids(subscribed: &HashSet<AssetId>, asset_ids: Vec<AssetId>) -> Vec<AssetId> {
    let mut seen = subscribed.clone();
    asset_ids.into_iter().filter(|asset_id| seen.insert(asset_id.clone())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use primitives::Chain;

    #[test]
    fn test_new_asset_ids_skips_subscribed_and_duplicates() {
        let subscribed: HashSet<AssetId> = [AssetId::from_chain(Chain::Bitcoin)].into_iter().collect();
        let result = new_asset_ids(&subscribed, vec![AssetId::from_chain(Chain::Bitcoin), AssetId::from_chain(Chain::Ethereum), AssetId::from_chain(Chain::Ethereum)]);
        assert_eq!(result, vec![AssetId::from_chain(Chain::Ethereum)]);
    }
}
