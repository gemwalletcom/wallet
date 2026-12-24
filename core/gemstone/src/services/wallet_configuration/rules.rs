use primitives::{AccountStatuses, AddressStatus, AssetId, BannerEvent, WalletId};
use strum::IntoEnumIterator;

use crate::services::banner::GemBannerKey;

pub fn status_banners(wallet_id: &WalletId, account: &AccountStatuses) -> Vec<(GemBannerKey, bool)> {
    AddressStatus::iter()
        .filter_map(|status| {
            let key = GemBannerKey {
                wallet_id: Some(wallet_id.clone()),
                asset_id: Some(AssetId::from_chain(account.chain)),
                event: banner_event(status)?,
            };
            Some((key, account.statuses.contains(&status)))
        })
        .collect()
}

fn banner_event(status: AddressStatus) -> Option<BannerEvent> {
    match status {
        AddressStatus::ExternallyControlled => Some(BannerEvent::AccountBlockedMultiSignature),
        AddressStatus::SmartAccount7702 => None,
    }
}

pub fn merged_account_statuses(saved: Vec<AccountStatuses>, checked: Vec<AccountStatuses>) -> Vec<AccountStatuses> {
    let unchecked = saved.into_iter().filter(|account| !checked.iter().any(|other| other.chain == account.chain)).collect::<Vec<_>>();
    let mut accounts = checked.into_iter().filter(|account| !account.statuses.is_empty()).chain(unchecked).collect::<Vec<_>>();
    accounts.sort_by_key(|account| account.chain);
    accounts
}

#[cfg(test)]
mod tests {
    use super::*;
    use primitives::Chain;

    #[test]
    fn test_merged_account_statuses() {
        let polygon = AccountStatuses::mock(Chain::Polygon, vec![AddressStatus::SmartAccount7702]);
        let tron = AccountStatuses::mock(Chain::Tron, vec![AddressStatus::ExternallyControlled]);
        let clean = AccountStatuses::mock(Chain::Polygon, vec![]);

        assert_eq!(merged_account_statuses(vec![polygon.clone()], vec![]), vec![polygon.clone()]);
        assert_eq!(merged_account_statuses(vec![polygon.clone(), tron.clone()], vec![clean]), vec![tron]);
        assert_eq!(merged_account_statuses(vec![], vec![polygon.clone()]), vec![polygon]);
    }
}
