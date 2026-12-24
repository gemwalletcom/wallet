use primitives::{AssetId, BannerEvent, WalletConfiguration, WalletId};

use crate::services::banner::GemBannerKey;

pub fn externally_controlled_banners(wallet_id: &WalletId, configuration: &WalletConfiguration) -> Vec<GemBannerKey> {
    configuration
        .externally_controlled_accounts
        .iter()
        .map(|account| GemBannerKey {
            wallet_id: Some(wallet_id.clone()),
            asset_id: Some(AssetId::from_chain(account.chain)),
            event: BannerEvent::AccountBlockedMultiSignature,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use primitives::{Chain, ChainAddress};

    #[test]
    fn test_externally_controlled_banners_one_per_account() {
        let wallet_id = WalletId::Multicoin("0x1".into());
        let configuration = WalletConfiguration {
            multi_signature_accounts: vec![],
            externally_controlled_accounts: vec![ChainAddress::new(Chain::Tron, "t1".into()), ChainAddress::new(Chain::Solana, "s1".into())],
        };
        let empty = WalletConfiguration {
            multi_signature_accounts: vec![],
            externally_controlled_accounts: vec![],
        };

        assert_eq!(
            externally_controlled_banners(&wallet_id, &configuration),
            vec![
                GemBannerKey {
                    wallet_id: Some(wallet_id.clone()),
                    asset_id: Some(AssetId::from_chain(Chain::Tron)),
                    event: BannerEvent::AccountBlockedMultiSignature,
                },
                GemBannerKey {
                    wallet_id: Some(wallet_id.clone()),
                    asset_id: Some(AssetId::from_chain(Chain::Solana)),
                    event: BannerEvent::AccountBlockedMultiSignature,
                },
            ]
        );
        assert!(externally_controlled_banners(&wallet_id, &empty).is_empty());
    }
}
