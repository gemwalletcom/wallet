use std::collections::HashSet;

use chain_primitives::checksum_address;
use gem_address::parse_address;
use primitives::asset_score::AssetRank;
use primitives::{ChainAddress, ScanAddressTarget, ScanProvider, ScanTransactionPayload, ScanType, TransactionType};

use super::model::{ScanDetection, ScanFinding, ScanPlan, ScanTargets, TransactionScanInput};
use super::subject::{ScanSubject, scan_subjects};
use crate::{AddressPoisoningTarget, AddressTarget, WebsiteTarget};

pub fn plan_transaction_scan(input: &TransactionScanInput, enabled_providers: &HashSet<ScanProvider>) -> ScanPlan {
    let payload = &input.payload;
    let chain = payload.target.asset_id.chain;
    let target = checksum_address(&payload.target.address, chain);
    let is_target_verified = input.addresses.iter().any(|address| address.is_verified_for(chain, &target));
    let subjects = scan_subjects(payload);
    let cached = cached_detections(input, &subjects, is_target_verified)
        .into_iter()
        .filter(|detection| enabled_providers.contains(&detection.provider))
        .collect::<Vec<_>>();
    let detections = local_detections(input, &subjects)
        .into_iter()
        .filter(|detection| enabled_providers.contains(&detection.provider))
        .chain(cached.iter().cloned())
        .collect::<Vec<_>>();

    let has_website = subjects.iter().any(|subject| subject.scan_type == ScanType::Website);
    let is_resolved = detections.iter().any(|detection| detection.is_enforced) || (is_target_verified && !has_website);
    let is_skipped = |scan_type: ScanType| (is_target_verified && is_address_type(scan_type)) || cached.iter().any(|detection| detection.scan_type == scan_type);
    let targets = provider_targets(payload, &subjects).filter(|_| !is_resolved).map(|targets| targets.retain(|scan_type| !is_skipped(scan_type)));
    let safe: Vec<ScanType> = match &targets {
        Some(targets) => ScanType::all().into_iter().filter(|scan_type| targets.contains(*scan_type) && input.safe.contains(scan_type)).collect(),
        None => vec![],
    };

    ScanPlan {
        subjects,
        detections,
        is_memo_required: input.addresses.iter().any(|address| address.is_memo_required == Some(true)),
        targets: targets.map(|targets| targets.retain(|scan_type| !safe.contains(&scan_type))),
        safe,
    }
}

fn is_address_type(scan_type: ScanType) -> bool {
    matches!(scan_type, ScanType::Address | ScanType::AddressPoisoning)
}

fn local_detections(input: &TransactionScanInput, subjects: &[ScanSubject]) -> Vec<ScanDetection> {
    let addresses = input
        .addresses
        .iter()
        .filter(|address| address.is_malicious == Some(true))
        .map(|address| ScanDetection::internal(ScanType::Address, ScanFinding::Address(ChainAddress::new(address.chain, address.address.clone())), address.address.clone(), "manual", true));
    let is_asset_enforced = input.enforced.contains(&ScanType::Asset);
    let assets = input
        .assets
        .iter()
        .filter(|asset| asset.score.rank <= AssetRank::Spam.threshold())
        .map(|asset| ScanDetection::internal(ScanType::Asset, ScanFinding::Asset(asset.asset.id.clone()), asset.asset.id.to_string(), "spam", is_asset_enforced));
    let is_website_enforced = input.enforced.contains(&ScanType::Website);
    let websites = subjects
        .iter()
        .filter(|subject| subject.scan_type == ScanType::Website && input.websites.contains(&subject.target))
        .map(|subject| ScanDetection::internal(ScanType::Website, subject.finding.clone(), subject.target.clone(), "manual", is_website_enforced));
    addresses.chain(assets).chain(websites).collect()
}

fn cached_detections(input: &TransactionScanInput, subjects: &[ScanSubject], is_target_verified: bool) -> Vec<ScanDetection> {
    subjects
        .iter()
        .filter(|subject| !(is_target_verified && is_address_type(subject.scan_type)))
        .filter_map(|subject| {
            let verdict = input.verdicts.iter().find(|verdict| subject.matches(verdict))?;
            Some(ScanDetection::provider(subject, verdict.provider, verdict.reason.clone(), input.enforced.contains(&subject.scan_type), true))
        })
        .collect()
}

fn provider_targets(payload: &ScanTransactionPayload, subjects: &[ScanSubject]) -> Option<ScanTargets> {
    let address = address_target(&payload.target);
    let poisoning = match payload.transaction_type {
        TransactionType::Transfer | TransactionType::TransferNFT => address.clone().zip(address_target(&payload.origin)).map(|(target, origin)| AddressPoisoningTarget {
            target,
            user_address: origin.address,
        }),
        TransactionType::StakeDelegate
        | TransactionType::StakeUndelegate
        | TransactionType::StakeRewards
        | TransactionType::StakeRedelegate
        | TransactionType::StakeWithdraw
        | TransactionType::StakeFreeze
        | TransactionType::StakeUnfreeze => return None,
        TransactionType::Swap
        | TransactionType::TokenApproval
        | TransactionType::AssetActivation
        | TransactionType::SmartContractCall
        | TransactionType::PerpetualOpenPosition
        | TransactionType::PerpetualClosePosition
        | TransactionType::PerpetualModifyPosition
        | TransactionType::EarnDeposit
        | TransactionType::EarnWithdraw => None,
    };
    let website = payload.website.clone().filter(|_| subjects.iter().any(|subject| subject.scan_type == ScanType::Website)).map(|website| WebsiteTarget { website });
    Some(ScanTargets { address, poisoning, website })
}

fn address_target(target: &ScanAddressTarget) -> Option<AddressTarget> {
    let chain = target.asset_id.chain;
    parse_address(&target.address, chain).map(|address| AddressTarget { chain, address })
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use primitives::asset_score::AssetRank;
    use primitives::testkit::signer_mock::{TEST_EVM_RECIPIENT, TEST_EVM_SENDER};
    use primitives::{AssetBasic, AssetId, Chain, ScanAddress, ScanTransactionPayload, ScanVerdict};

    use super::*;
    use crate::{AddressPoisoningTarget, AddressTarget, WebsiteTarget};

    fn payload(transaction_type: TransactionType, website: Option<&str>) -> ScanTransactionPayload {
        ScanTransactionPayload {
            transaction_type,
            website: website.map(str::to_string),
            ..ScanTransactionPayload::mock_with_assets(AssetId::from_chain(Chain::SmartChain), AssetId::from_chain(Chain::SmartChain))
        }
    }

    fn verified(address: &str) -> ScanAddress {
        ScanAddress::contract(Chain::SmartChain, address, "Verified")
    }

    fn verdict(scan_type: ScanType, chain: Option<Chain>, target: &str) -> ScanVerdict {
        ScanVerdict {
            scan_type,
            chain,
            target: target.to_string(),
            provider: ScanProvider::HashDit,
            reason: Some("phishing".to_string()),
        }
    }

    fn spam_asset(asset_id: AssetId) -> AssetBasic {
        let mut asset = AssetBasic::mock_with_price(Chain::SmartChain, 1.0, 0.0);
        asset.asset.id = asset_id;
        asset.score.rank = AssetRank::Spam.threshold();
        asset
    }

    fn plan_all(input: &TransactionScanInput) -> ScanPlan {
        plan_transaction_scan(input, &ScanProvider::all().into_iter().collect())
    }

    #[test]
    fn test_plan_skips_cached_safe_types() {
        let mut input = TransactionScanInput::mock(payload(TransactionType::Transfer, Some("https://example.com")));
        input.safe = HashSet::from([ScanType::Address]);

        let plan = plan_all(&input);
        let targets = plan.targets.unwrap();

        assert_eq!(plan.safe, vec![ScanType::Address]);
        assert_eq!(targets.address, None);
        assert!(targets.poisoning.is_some());
        assert!(targets.website.is_some());
    }

    #[test]
    fn test_plan_verified_target_ignores_cached_safe_address() {
        let mut input = TransactionScanInput::mock(payload(TransactionType::SmartContractCall, Some("https://example.com")));
        input.addresses = vec![verified(TEST_EVM_RECIPIENT)];
        input.safe = HashSet::from([ScanType::Address]);

        assert!(plan_all(&input).safe.is_empty());
    }

    #[test]
    fn test_plan_scans_recipient_targets() {
        let plan = plan_all(&TransactionScanInput::mock(payload(TransactionType::Transfer, Some("https://example.com"))));
        let address = AddressTarget {
            chain: Chain::SmartChain,
            address: TEST_EVM_RECIPIENT.to_string(),
        };

        assert_eq!(
            plan.targets,
            Some(ScanTargets {
                address: Some(address.clone()),
                poisoning: Some(AddressPoisoningTarget {
                    target: address,
                    user_address: TEST_EVM_SENDER.to_string(),
                }),
                website: Some(WebsiteTarget { website: "https://example.com".to_string() }),
            })
        );
    }

    #[test]
    fn test_plan_asks_providers_about_the_checksummed_address() {
        let address = AddressTarget {
            chain: Chain::SmartChain,
            address: TEST_EVM_RECIPIENT.to_string(),
        };
        for sent in [TEST_EVM_RECIPIENT.to_lowercase(), TEST_EVM_RECIPIENT.trim_start_matches("0x").to_string(), format!(" {TEST_EVM_RECIPIENT}\n")] {
            let mut input = TransactionScanInput::mock(payload(TransactionType::Transfer, None));
            input.payload.target.address = sent;

            let plan = plan_all(&input);
            let targets = plan.targets.unwrap();

            assert_eq!(plan.subjects[0].target, address.address);
            assert_eq!(targets.address, Some(address.clone()));
            assert_eq!(targets.poisoning.unwrap().target, address);
        }
    }

    #[test]
    fn test_plan_skips_poisoning_for_contract_calls() {
        let targets = plan_all(&TransactionScanInput::mock(payload(TransactionType::Swap, None))).targets.unwrap();

        assert!(targets.address.is_some());
        assert!(targets.poisoning.is_none());
    }

    #[test]
    fn test_plan_skips_empty_address() {
        let mut payload = payload(TransactionType::SmartContractCall, Some("https://example.com"));
        payload.target.address = String::new();

        let targets = plan_all(&TransactionScanInput::mock(payload)).targets.unwrap();

        assert_eq!(targets.address, None);
        assert_eq!(targets.poisoning, None);
        assert!(targets.website.is_some());
    }

    #[test]
    fn test_plan_sends_only_valid_addresses_to_providers() {
        let mut target = payload(TransactionType::Transfer, None);
        target.target.address = "../../admin?a=b".to_string();
        let mut origin = payload(TransactionType::Transfer, None);
        origin.origin.address = "../../admin?a=b".to_string();

        let plan = plan_all(&TransactionScanInput::mock(target));
        assert_eq!(plan.subjects[0].target, "../../admin?a=b");
        assert_eq!(plan.targets, Some(ScanTargets { address: None, poisoning: None, website: None }));

        let targets = plan_all(&TransactionScanInput::mock(origin)).targets.unwrap();
        assert!(targets.address.is_some());
        assert_eq!(targets.poisoning, None);
    }

    #[test]
    fn test_plan_skips_invalid_website() {
        let targets = plan_all(&TransactionScanInput::mock(payload(TransactionType::SmartContractCall, Some("invalid website")))).targets.unwrap();

        assert_eq!(targets.website, None);
        assert!(targets.address.is_some());
    }

    #[test]
    fn test_plan_skips_staking() {
        let plan = plan_all(&TransactionScanInput::mock(payload(TransactionType::StakeDelegate, Some("https://example.com"))));

        assert_eq!(plan.targets, None);
    }

    #[test]
    fn test_plan_verified_target_without_website_is_resolved() {
        let mut input = TransactionScanInput::mock(payload(TransactionType::Transfer, None));
        input.addresses = vec![verified(TEST_EVM_RECIPIENT)];

        assert_eq!(plan_all(&input).targets, None);
    }

    #[test]
    fn test_plan_verified_target_still_scans_website() {
        let mut input = TransactionScanInput::mock(payload(TransactionType::SmartContractCall, Some("https://bnbdaily.finance/")));
        input.addresses = vec![verified(TEST_EVM_RECIPIENT)];

        let targets = plan_all(&input).targets.unwrap();

        assert_eq!(targets.address, None);
        assert_eq!(targets.poisoning, None);
        assert_eq!(
            targets.website,
            Some(WebsiteTarget {
                website: "https://bnbdaily.finance/".to_string()
            })
        );
    }

    #[test]
    fn test_plan_verified_checksummed_row_matches_lowercase_target() {
        let mut input = TransactionScanInput::mock(payload(TransactionType::SmartContractCall, None));
        input.payload.target.address = "0x8feab81d36e7576107d5de0758c1b839be31b4f6".to_string();
        input.addresses = vec![verified("0x8feAB81D36E7576107D5dE0758c1b839Be31B4F6")];

        assert_eq!(plan_all(&input).targets, None);
    }

    #[test]
    fn test_plan_flagged_address_is_resolved() {
        let mut flagged = verified(TEST_EVM_RECIPIENT);
        flagged.is_malicious = Some(true);
        let mut input = TransactionScanInput::mock(payload(TransactionType::Transfer, None));
        input.addresses = vec![flagged];

        let plan = plan_all(&input);

        assert_eq!(plan.targets, None);
        assert_eq!(plan.detections[0].provider, ScanProvider::Internal);
        assert_eq!(plan.detections[0].reason.as_deref(), Some("manual"));
    }

    #[test]
    fn test_plan_enforced_verdict_is_resolved() {
        let mut input = TransactionScanInput::mock(payload(TransactionType::Transfer, None));
        input.verdicts = vec![verdict(ScanType::Address, Some(Chain::SmartChain), TEST_EVM_RECIPIENT)];

        let plan = plan_all(&input);

        assert_eq!(plan.targets, None);
        assert!(plan.detections[0].is_cached);
        assert_eq!(plan.detections[0].provider, ScanProvider::HashDit);
        assert_eq!(plan.detections[0].reason.as_deref(), Some("phishing"));
    }

    #[test]
    fn test_plan_ignores_verdict_for_other_chain() {
        let mut input = TransactionScanInput::mock(payload(TransactionType::Transfer, None));
        input.verdicts = vec![verdict(ScanType::Address, Some(Chain::Ethereum), TEST_EVM_RECIPIENT)];

        let plan = plan_all(&input);

        assert!(plan.detections.is_empty());
        assert!(plan.targets.unwrap().address.is_some());
    }

    #[test]
    fn test_plan_dry_run_verdict_skips_only_its_type() {
        let mut input = TransactionScanInput::mock(payload(TransactionType::Transfer, Some("https://example.com")));
        input.enforced.remove(&ScanType::Website);
        input.verdicts = vec![verdict(ScanType::Website, None, "example.com")];

        let plan = plan_all(&input);
        let targets = plan.targets.unwrap();

        assert!(!plan.detections[0].is_enforced);
        assert_eq!(targets.website, None);
        assert!(targets.address.is_some());
    }

    #[test]
    fn test_plan_spam_asset() {
        let token = AssetId::from_token(Chain::SmartChain, "0x123");
        let mut input = TransactionScanInput::mock(ScanTransactionPayload::mock_with_assets(token.clone(), token.clone()));
        input.assets = vec![spam_asset(token)];
        let plan = plan_all(&input);
        assert_eq!(plan.targets, None);
        assert_eq!(plan.detections[0].provider, ScanProvider::Internal);

        input.enforced.remove(&ScanType::Asset);
        let plan = plan_all(&input);
        assert!(!plan.detections[0].is_enforced);
        assert!(plan.targets.is_some());
    }

    #[test]
    fn test_plan_internal_provider_disabled() {
        let token = AssetId::from_token(Chain::SmartChain, "0x123");
        let mut input = TransactionScanInput::mock(ScanTransactionPayload::mock_with_assets(token.clone(), token.clone()));
        input.addresses = vec![ScanAddress {
            is_malicious: Some(true),
            ..verified(TEST_EVM_RECIPIENT)
        }];
        input.assets = vec![spam_asset(token)];
        let enabled_providers = ScanProvider::all().into_iter().filter(|provider| *provider != ScanProvider::Internal).collect();

        let plan = plan_transaction_scan(&input, &enabled_providers);

        assert!(plan.detections.is_empty());
        assert!(plan.targets.is_some());
    }

    #[test]
    fn test_plan_disabled_provider_ignores_cached_verdict() {
        let mut input = TransactionScanInput::mock(payload(TransactionType::Transfer, None));
        input.verdicts = vec![verdict(ScanType::Address, Some(Chain::SmartChain), TEST_EVM_RECIPIENT)];
        let enabled_providers = ScanProvider::all().into_iter().filter(|provider| *provider != ScanProvider::HashDit).collect();

        let plan = plan_transaction_scan(&input, &enabled_providers);

        assert!(plan.detections.is_empty());
        assert!(plan.targets.unwrap().address.is_some());
    }
}
