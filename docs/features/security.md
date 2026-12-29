# Security providers

Symbols are explained in [Core Features and Providers](../FEATURES.md#symbols).

Security checks cover malicious addresses, address poisoning, websites, and tokens. Core confirmation requests transaction scans only for `Transfer`, `Swap`, `TokenApprove`, `Generic`, and `Payment` inputs. All other input types skip the scan API entirely. Staking requests from older clients still use local security checks only on the backend. Each check type has a backend flag, `scanTypeEnable.address`, `scanTypeEnable.address_poisoning`, `scanTypeEnable.website`, and `scanTypeEnable.asset` (default `true`); a disabled type still runs and is recorded, but never blocks and does not count toward a complete scan. A locally verified destination on the matching chain skips provider checks after local fraud and token checks pass. Cross-chain address-name fallbacks do not carry verification. Transaction providers have independent `scanProviderEnable.internal`, `scanProviderEnable.blockscout`, `scanProviderEnable.goplus`, `scanProviderEnable.hashdit`, and `scanProviderEnable.tronscan` flags (default `true`). The API reads all of these flags through its 60-second config cache, so a change applies within a minute without a restart.

The internal provider blocks manually flagged addresses, exact website hosts in `scan_websites`, and spam-ranked assets. Unlisted websites still need a remote website provider for a complete scan.

Blockscout's address poisoning check reads the recipient's scam badge (`is_scam`) on the Blockscout API through the indexer's `blockscout` settings. It does not compare the recipient with the sender's history, so it flags only addresses Blockscout has already marked.

| Provider | Address security | Address poisoning | Website security | Token security |
| --- | --- | --- | :---: | --- |
| Internal | Manual address blocks | ❌ | Manual host blocks | Spam-ranked assets |
| [Blockscout](../../core/crates/security/src/providers/blockscout/provider.rs) | ❌ | [EVM subset](../../core/crates/security/src/providers/blockscout/mapper.rs) | ❌ | ❌ |
| [GoPlus](../../core/crates/security/src/providers/goplus/provider.rs) | [EVM subset](../../core/crates/security/src/providers/goplus/mapper.rs), Tron | ❌ | ❌ | [EVM subset](../../core/crates/security/src/providers/goplus/mapper.rs), Tron |
| [HashDit](../../core/crates/security/src/providers/hashdit/provider.rs) | [EVM subset](../../core/crates/security/src/providers/hashdit/mapper.rs) | [EVM subset](../../core/crates/security/src/providers/hashdit/mapper.rs), Tron | ✅ | [EVM subset](../../core/crates/security/src/providers/hashdit/mapper.rs), Solana |
| [Jupiter](../../core/crates/security/src/providers/jupiter/provider.rs) | ❌ | ❌ | ❌ | Solana |
| [Tronscan](../../core/crates/security/src/providers/tronscan/provider.rs) | Tron | ❌ | ❌ | Tron |

<sub>Reviewed 2026-09-10. Sources: [provider factory](../../core/crates/security/src/factory.rs), [HashDit chain mapping](../../core/crates/security/src/providers/hashdit/mapper.rs), [Blockscout chain mapping](../../core/crates/security/src/providers/blockscout/mapper.rs), [Blockscout address](https://docs.blockscout.com/api-reference/addresses/retrieve-detailed-information-about-a-specific-address-or-contract), [HashDit Address Security](https://docs.hashdit.io/api-reference/endpoint/address-security-v2/supported-chains), [Address Poisoning](https://docs.hashdit.io/api-reference/endpoint/address-poisoning/supported-chains), [Domain Security](https://docs.hashdit.io/api-reference/endpoint/domain-security), and [Solana Token Security](https://docs.hashdit.io/api-reference/endpoint/solana-token-security).</sub>
