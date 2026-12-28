# Core Features and Providers

This document summarizes supported chain capabilities and provider coverage. Runtime availability also depends on server-provided asset flags. Address history describes backend coverage; direct RPC clients may offer less history.

For new chain proposals, see [New Blockchain Requirements](BLOCKCHAIN_REQUIREMENTS.md). All additions require team review and approval.

Availability legend used across comparison tables:

- ✅ = supported
- ❌ = not supported
- ➖ = not applicable
- 🏗️ = TODO
- ⚪ = not planned
- 🪦 = deprecated

Use `➖` only when the capability does not apply to the chain or provider. Use `❌` when it applies but is unavailable. Use `⚪` when support is intentionally not planned. Use `🪦` when the provider has deprecated support.

Review cadence: weekly, and immediately when a referenced Core mapping changes.

| Chain | Type | Address history | Simulation | WalletConnect | Swap | Stake | NFT | DeFi |
| --- | --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| Bitcoin | Bitcoin | ✅ | ➖ | 🏗️ | ✅ | ➖ | ➖ | ➖ |
| Bitcoin Cash | Bitcoin | ✅ | ➖ | ➖ | ✅ | ➖ | ➖ | ➖ |
| Litecoin | Bitcoin | ✅ | ➖ | ➖ | ✅ | ➖ | ➖ | ➖ |
| Ethereum | EVM | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| BNB Chain | EVM | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| Solana | Solana | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| Polygon | EVM | ✅ | ✅ | ✅ | ✅ | ➖ | ✅ | ✅ |
| THORChain | Cosmos | ✅ | ❌ | ➖ | ✅ | ➖ | ➖ | ❌ |
| MayaChain | Cosmos | ✅ | ❌ | ➖ | ❌ | ➖ | ➖ | ❌ |
| Cosmos | Cosmos | ✅ | ❌ | ➖ | ✅ | ✅ | ❌ | ❌ |
| Osmosis | Cosmos | ✅ | ❌ | ➖ | ✅ | ✅ | ❌ | ❌ |
| Arbitrum | EVM | ✅ | ✅ | ✅ | ✅ | ➖ | ❌ | ✅ |
| TON | TON | ✅ | ✅ | ✅ | ✅ | ❌ | ✅ | ❌ |
| Tron | Tron | ✅ | ✅ | ✅ | ✅ | ✅ | ❌ | ❌ |
| Dogecoin | Bitcoin | ✅ | ➖ | ➖ | ✅ | ➖ | ➖ | ➖ |
| Dash | Bitcoin | ✅ | ➖ | ➖ | ✅ | ➖ | ➖ | ➖ |
| Zcash | Bitcoin | ✅ | ➖ | ➖ | ✅ | ➖ | ➖ | ➖ |
| Optimism | EVM | ✅ | ✅ | ✅ | ✅ | ➖ | ❌ | ✅ |
| Aptos | Aptos | ✅ | ❌ | ➖ | ✅ | ✅ | ❌ | ❌ |
| Base | EVM | ✅ | ✅ | ✅ | ✅ | ➖ | ❌ | ✅ |
| Avalanche C-Chain | EVM | ✅ | ✅ | ✅ | ✅ | ➖ | ❌ | ✅ |
| Sui | Sui | ✅ | ✅ | ✅ | ✅ | ✅ | ❌ | ❌ |
| XRP Ledger | XRP | ✅ | ❌ | ➖ | ✅ | ➖ | ❌ | ❌ |
| opBNB | EVM | ❌ | ✅ | ✅ | ✅ | ➖ | ❌ | ❌ |
| Fantom | EVM | ✅ | ✅ | ✅ | ✅ | ❌ | ❌ | ✅ |
| Gnosis | EVM | ✅ | ✅ | ✅ | ✅ | ❌ | ❌ | ✅ |
| Celestia | Cosmos | ✅ | ❌ | ➖ | ❌ | ✅ | ➖ | ❌ |
| Injective | Cosmos | ✅ | ❌ | ➖ | ❌ | ✅ | ❌ | ❌ |
| Sei | Cosmos | ✅ | ❌ | ➖ | ❌ | ✅ | ❌ | ❌ |
| Sei EVM | EVM | ❌ | ✅ | ✅ | ✅ | ❌ | ❌ | ❌ |
| Manta | EVM | ❌ | ✅ | ✅ | ✅ | ➖ | ❌ | ❌ |
| Blast | EVM | ✅ | ✅ | ✅ | 🪦 | ➖ | ❌ | ❌ |
| Noble | Cosmos | ✅ | ❌ | ➖ | ❌ | ➖ | ➖ | ❌ |
| ZKsync | EVM | ✅ | ✅ | ✅ | ✅ | ➖ | ❌ | ✅ |
| Linea | EVM | ✅ | ✅ | ✅ | ✅ | ➖ | ❌ | ✅ |
| Mantle | EVM | ❌ | ✅ | ✅ | ✅ | ➖ | ❌ | ❌ |
| Celo | EVM | ✅ | ✅ | ✅ | ✅ | ❌ | ❌ | ✅ |
| NEAR | NEAR | ✅ | ❌ | ➖ | ✅ | ❌ | ❌ | ❌ |
| World Chain | EVM | ✅ | ✅ | ✅ | ✅ | ➖ | ❌ | ❌ |
| Stellar | Stellar | ✅ | ❌ | ➖ | ✅ | ➖ | ❌ | ❌ |
| Sonic | EVM | ❌ | ✅ | ✅ | ✅ | ❌ | ❌ | ❌ |
| Algorand | Algorand | ✅ | ❌ | ➖ | ✅ | ❌ | ❌ | ❌ |
| Polkadot | Polkadot | ✅ | ❌ | ➖ | ✅ | ❌ | ❌ | ❌ |
| Plasma | EVM | ❌ | ✅ | ✅ | ✅ | ❌ | ❌ | ❌ |
| Cardano | Cardano | ✅ | ❌ | ➖ | ✅ | ❌ | ❌ | ❌ |
| Abstract | EVM | ✅ | ✅ | ✅ | 🪦 | ➖ | ❌ | ❌ |
| Berachain | EVM | ✅ | ✅ | ✅ | ✅ | ❌ | ❌ | ❌ |
| Ink | EVM | ✅ | ✅ | ✅ | ✅ | ➖ | ❌ | ❌ |
| Unichain | EVM | ✅ | ✅ | ✅ | ✅ | ➖ | ❌ | ❌ |
| Hyperliquid | EVM | ✅ | ✅ | ✅ | ✅ | ➖ | ❌ | ❌ |
| HyperCore | HyperCore | ✅ | ❌ | ➖ | ✅ | ✅ | ➖ | ❌ |
| Monad | EVM | ✅ | ✅ | ✅ | ✅ | ✅ | ❌ | ❌ |
| X Layer | EVM | ✅ | ✅ | ✅ | ✅ | ➖ | ❌ | ❌ |
| Robinhood Chain | EVM | ✅ | ✅ | ✅ | ✅ | ➖ | ❌ | ❌ |
| Stable | EVM | ❌ | ✅ | ✅ | ✅ | ❌ | ❌ | ❌ |
| Tempo | EVM | ❌ | ✅ | ✅ | ✅ | ❌ | ❌ | ❌ |
| Arc | EVM | ✅ | ✅ | ✅ | ✅ | ❌ | ✅ | ❌ |

<sub>Reviewed 2026-09-24. Sources: [chain list](../core/crates/primitives/src/chain.rs), [feature configuration](../core/crates/primitives/src/chain_config.rs), [address-history contract](../core/crates/chain_traits/src/lib.rs), [simulation implementations](../core/crates/gem_evm/src/provider/simulation.rs), [Solana](../core/crates/gem_solana/src/provider/simulation.rs), [Sui](../core/crates/gem_sui/src/provider/simulation.rs), [TON](../core/crates/gem_ton/src/provider/simulation.rs), [Tron](../core/crates/gem_tron/src/provider/simulation.rs), [WalletConnect chain configuration](../core/gemstone/src/config/wallet_connect.rs), and [WalletConnect request handlers](../core/crates/gem_wallet_connect/src/request_handler/mod.rs).</sub>

The Cetus package-version guard is not a stub: it turns one on-chain failure into a message the swap screen can show, and it clears itself when the built-in version catches up.

## WalletConnect

The status is based on both the chains returned by Core configuration and the methods accepted by the Core request dispatcher. Method-set links open the chain-specific handler.

In this section, `➖` means WalletConnect does not publish an ecosystem method-set reference for that Gem chain; it is not an implementation TODO. Bitcoin is `🏗️` because WalletConnect does publish a `bip122` method set and Core does not implement it.

### Supported method sets

| Method set | Namespace | Core-supported methods | Published methods missing in Core | WalletConnect reference |
| --- | --- | --- | --- | --- |
| Bitcoin (TODO) | `bip122` | None | `getAccountAddresses`<br>`signMessage`<br>`signPsbt`<br>`sendTransfer` | <sub>[spec](https://docs.walletconnect.network/wallet-sdk/chain-support/bitcoin)</sub> |
| [EVM](../core/crates/gem_wallet_connect/src/request_handler/ethereum.rs) | `eip155` | `eth_chainId`<br>`personal_sign`<br>`eth_signTypedData`<br>`eth_signTypedData_v4`<br>`eth_signTransaction`<br>`eth_sendTransaction`<br>`wallet_addEthereumChain`<br>`wallet_switchEthereumChain` | `eth_sign`<br>`eth_sendRawTransaction` | <sub>[spec](https://docs.walletconnect.network/wallet-sdk/chain-support/evm)</sub> |
| [Solana](../core/crates/gem_wallet_connect/src/request_handler/solana.rs) | `solana` | `solana_signMessage`<br>`solana_signTransaction`<br>`solana_signAndSendTransaction`<br>`solana_signAllTransactions` | `solana_getAccounts`<br>`solana_requestAccounts` | <sub>[spec](https://docs.walletconnect.network/wallet-sdk/chain-support/solana)</sub> |
| [Sui](../core/crates/gem_wallet_connect/src/request_handler/sui.rs) | `sui` | `sui_getAccounts`<br>`sui_signPersonalMessage`<br>`sui_signTransaction`<br>`sui_signAndExecuteTransaction` | ➖ | <sub>[spec](https://docs.walletconnect.network/wallet-sdk/chain-support/sui)</sub> |
| [TON](../core/crates/gem_wallet_connect/src/request_handler/ton.rs) | `ton` | `ton_sendMessage`<br>`ton_signData` | ➖ | <sub>[spec](https://docs.walletconnect.network/wallet-sdk/chain-support/ton)</sub> |
| [Tron](../core/crates/gem_wallet_connect/src/request_handler/tron.rs) | `tron` | `tron_signMessage`<br>`tron_signTransaction`<br>`tron_sendTransaction` | `tron_getBalance` (optional) | <sub>[spec](https://docs.walletconnect.network/wallet-sdk/chain-support/tron)</sub> |

Core's session-wide method list, consumed by both platform approval paths and by the one-click-auth namespace, advertises only the methods the request handler accepts. A method the handler cannot serve is absent from the method enum, so an incoming request for it reads as unsupported. `solana_signAllTransactions` signs each transaction of the batch after its own review and answers with every signed transaction in the order received.

### Chain coverage

| Chain | Status | Namespace | Supported methods |
| --- | :---: | --- | --- |
| Bitcoin | 🏗️ | `bip122` | ❌ (0/4 published methods) |
| Bitcoin Cash | ➖ | ➖ | ➖ |
| Litecoin | ➖ | ➖ | ➖ |
| Ethereum | ✅ | `eip155` | [EVM (8)](../core/crates/gem_wallet_connect/src/request_handler/ethereum.rs) |
| BNB Chain | ✅ | `eip155` | [EVM (8)](../core/crates/gem_wallet_connect/src/request_handler/ethereum.rs) |
| Solana | ✅ | `solana` | [Solana (4)](../core/crates/gem_wallet_connect/src/request_handler/solana.rs) |
| Polygon | ✅ | `eip155` | [EVM (8)](../core/crates/gem_wallet_connect/src/request_handler/ethereum.rs) |
| THORChain | ➖ | ➖ | ➖ |
| MayaChain | ➖ | ➖ | ➖ |
| Cosmos | ➖ | ➖ | ➖ |
| Osmosis | ➖ | ➖ | ➖ |
| Arbitrum | ✅ | `eip155` | [EVM (8)](../core/crates/gem_wallet_connect/src/request_handler/ethereum.rs) |
| TON | ✅ | `ton` | [TON (2)](../core/crates/gem_wallet_connect/src/request_handler/ton.rs) |
| Tron | ✅ | `tron` | [Tron (3)](../core/crates/gem_wallet_connect/src/request_handler/tron.rs) |
| Dogecoin | ➖ | ➖ | ➖ |
| Dash | ➖ | ➖ | ➖ |
| Zcash | ➖ | ➖ | ➖ |
| Optimism | ✅ | `eip155` | [EVM (8)](../core/crates/gem_wallet_connect/src/request_handler/ethereum.rs) |
| Aptos | ➖ | ➖ | ➖ |
| Base | ✅ | `eip155` | [EVM (8)](../core/crates/gem_wallet_connect/src/request_handler/ethereum.rs) |
| Avalanche C-Chain | ✅ | `eip155` | [EVM (8)](../core/crates/gem_wallet_connect/src/request_handler/ethereum.rs) |
| Sui | ✅ | `sui` | [Sui (4)](../core/crates/gem_wallet_connect/src/request_handler/sui.rs) |
| XRP Ledger | ➖ | ➖ | ➖ |
| opBNB | ✅ | `eip155` | [EVM (8)](../core/crates/gem_wallet_connect/src/request_handler/ethereum.rs) |
| Fantom | ✅ | `eip155` | [EVM (8)](../core/crates/gem_wallet_connect/src/request_handler/ethereum.rs) |
| Gnosis | ✅ | `eip155` | [EVM (8)](../core/crates/gem_wallet_connect/src/request_handler/ethereum.rs) |
| Celestia | ➖ | ➖ | ➖ |
| Injective | ➖ | ➖ | ➖ |
| Sei | ➖ | ➖ | ➖ |
| Sei EVM | ✅ | `eip155` | [EVM (8)](../core/crates/gem_wallet_connect/src/request_handler/ethereum.rs) |
| Manta | ✅ | `eip155` | [EVM (8)](../core/crates/gem_wallet_connect/src/request_handler/ethereum.rs) |
| Blast | ✅ | `eip155` | [EVM (8)](../core/crates/gem_wallet_connect/src/request_handler/ethereum.rs) |
| Noble | ➖ | ➖ | ➖ |
| ZKsync | ✅ | `eip155` | [EVM (8)](../core/crates/gem_wallet_connect/src/request_handler/ethereum.rs) |
| Linea | ✅ | `eip155` | [EVM (8)](../core/crates/gem_wallet_connect/src/request_handler/ethereum.rs) |
| Mantle | ✅ | `eip155` | [EVM (8)](../core/crates/gem_wallet_connect/src/request_handler/ethereum.rs) |
| Celo | ✅ | `eip155` | [EVM (8)](../core/crates/gem_wallet_connect/src/request_handler/ethereum.rs) |
| NEAR | ➖ | ➖ | ➖ |
| World Chain | ✅ | `eip155` | [EVM (8)](../core/crates/gem_wallet_connect/src/request_handler/ethereum.rs) |
| Stellar | ➖ | ➖ | ➖ |
| Sonic | ✅ | `eip155` | [EVM (8)](../core/crates/gem_wallet_connect/src/request_handler/ethereum.rs) |
| Algorand | ➖ | ➖ | ➖ |
| Polkadot | ➖ | ➖ | ➖ |
| Plasma | ✅ | `eip155` | [EVM (8)](../core/crates/gem_wallet_connect/src/request_handler/ethereum.rs) |
| Cardano | ➖ | ➖ | ➖ |
| Abstract | ✅ | `eip155` | [EVM (8)](../core/crates/gem_wallet_connect/src/request_handler/ethereum.rs) |
| Berachain | ✅ | `eip155` | [EVM (8)](../core/crates/gem_wallet_connect/src/request_handler/ethereum.rs) |
| Ink | ✅ | `eip155` | [EVM (8)](../core/crates/gem_wallet_connect/src/request_handler/ethereum.rs) |
| Unichain | ✅ | `eip155` | [EVM (8)](../core/crates/gem_wallet_connect/src/request_handler/ethereum.rs) |
| Hyperliquid | ✅ | `eip155` | [EVM (8)](../core/crates/gem_wallet_connect/src/request_handler/ethereum.rs) |
| HyperCore | ➖ | ➖ | ➖ |
| Monad | ✅ | `eip155` | [EVM (8)](../core/crates/gem_wallet_connect/src/request_handler/ethereum.rs) |
| X Layer | ✅ | `eip155` | [EVM (8)](../core/crates/gem_wallet_connect/src/request_handler/ethereum.rs) |
| Robinhood Chain | ✅ | `eip155` | [EVM (8)](../core/crates/gem_wallet_connect/src/request_handler/ethereum.rs) |
| Stable | ✅ | `eip155` | [EVM (8)](../core/crates/gem_wallet_connect/src/request_handler/ethereum.rs) |
| Tempo | ✅ | `eip155` | [EVM (8)](../core/crates/gem_wallet_connect/src/request_handler/ethereum.rs) |
| Arc | ✅ | `eip155` | [EVM (8)](../core/crates/gem_wallet_connect/src/request_handler/ethereum.rs) |

<sub>Reviewed 2026-09-02. Sources: [advertised chains](../core/gemstone/src/config/wallet_connect.rs), [session method list](../core/gemstone/src/services/wallet_connect/rules.rs), [method identifiers](../core/crates/primitives/src/wallet_connector.rs), [Core dispatcher](../core/crates/gem_wallet_connect/src/request_handler/mod.rs), [approval](../core/gemstone/src/services/wallet_connect/client/mod.rs).</sub>

## Name resolution

[ENS](../core/crates/name_resolver/src/providers/ens/client.rs) resolves onchain and offchain address records through the Universal Resolver. Offchain lookups use ENS's CCIP Read server and return an address only after the resolver contract verifies the response; lookup or verification failures remain errors.

## Security providers

Security checks cover malicious addresses, address poisoning, websites, and tokens. Core confirmation requests transaction scans only for `Transfer`, `Swap`, `TokenApprove`, `Generic`, and `Payment` inputs. All other input types skip the scan API entirely. Staking requests from older clients still use local security checks only on the backend. Each check type has a backend flag, `scanTypeEnable.address`, `scanTypeEnable.address_poisoning`, `scanTypeEnable.website`, and `scanTypeEnable.asset` (default `true`); a disabled type still runs and is recorded, but never blocks and does not count toward a complete scan. A locally verified destination on the matching chain skips provider checks after local fraud and token checks pass. Cross-chain address-name fallbacks do not carry verification. Transaction providers have independent `scanProviderEnable.internal`, `scanProviderEnable.blockscout`, `scanProviderEnable.goplus`, `scanProviderEnable.hashdit`, and `scanProviderEnable.tronscan` flags (default `true`). The API reads all of these flags through its 60-second config cache, so a change applies within a minute without a restart.

The internal provider blocks manually flagged addresses, exact website hosts in `scan_websites`, and spam-ranked assets. Unlisted websites still need a remote website provider for a complete scan.

Blockscout's address poisoning check reads the recipient's scam badge (`is_scam`) on the Blockscout API through the indexer's `blockscout` settings. It does not compare the recipient with the sender's history, so it flags only addresses Blockscout has already marked.

| Provider | Address security | Address poisoning | Website security | Token security |
| --- | --- | --- | :---: | --- |
| Internal | Manual address blocks | ❌ | Manual host blocks | Spam-ranked assets |
| [Blockscout](../core/crates/security/src/providers/blockscout/provider.rs) | ❌ | [EVM subset](../core/crates/security/src/providers/blockscout/mapper.rs) | ❌ | ❌ |
| [GoPlus](../core/crates/security/src/providers/goplus/provider.rs) | [EVM subset](../core/crates/security/src/providers/goplus/mapper.rs), Tron | ❌ | ❌ | [EVM subset](../core/crates/security/src/providers/goplus/mapper.rs), Tron |
| [HashDit](../core/crates/security/src/providers/hashdit/provider.rs) | [EVM subset](../core/crates/security/src/providers/hashdit/mapper.rs) | [EVM subset](../core/crates/security/src/providers/hashdit/mapper.rs), Tron | ✅ | [EVM subset](../core/crates/security/src/providers/hashdit/mapper.rs), Solana |
| [Jupiter](../core/crates/security/src/providers/jupiter/provider.rs) | ❌ | ❌ | ❌ | Solana |
| [Tronscan](../core/crates/security/src/providers/tronscan/provider.rs) | Tron | ❌ | ❌ | Tron |

<sub>Reviewed 2026-09-10. Sources: [provider factory](../core/crates/security/src/factory.rs), [HashDit chain mapping](../core/crates/security/src/providers/hashdit/mapper.rs), [Blockscout chain mapping](../core/crates/security/src/providers/blockscout/mapper.rs), [Blockscout address](https://docs.blockscout.com/api-reference/addresses/retrieve-detailed-information-about-a-specific-address-or-contract), [HashDit Address Security](https://docs.hashdit.io/api-reference/endpoint/address-security-v2/supported-chains), [Address Poisoning](https://docs.hashdit.io/api-reference/endpoint/address-poisoning/supported-chains), [Domain Security](https://docs.hashdit.io/api-reference/endpoint/domain-security), and [Solana Token Security](https://docs.hashdit.io/api-reference/endpoint/solana-token-security).</sub>

## Transaction-indexing providers

The table lists backend address-history providers by chain. Chains marked unsupported have no address-history coverage.

| Gem chain | Providers |
| --- | --- |
| Bitcoin | [Node](../core/crates/gem_bitcoin/src/rpc/client.rs) |
| Bitcoin Cash | [Node](../core/crates/gem_bitcoin/src/rpc/client.rs) |
| Litecoin | [Node](../core/crates/gem_bitcoin/src/rpc/client.rs) |
| Ethereum | [Etherscan](../core/crates/gem_evm/src/rpc/etherscan.rs), [Ankr](../core/crates/gem_evm/src/rpc/ankr.rs), [Blockscout](../core/crates/gem_evm/src/rpc/blockscout.rs) |
| BNB Chain | [Ankr](../core/crates/gem_evm/src/rpc/ankr.rs) |
| Solana | [Node](../core/crates/gem_solana/src/rpc/client.rs) |
| Polygon | [Etherscan](../core/crates/gem_evm/src/rpc/etherscan.rs), [Ankr](../core/crates/gem_evm/src/rpc/ankr.rs), [Blockscout](../core/crates/gem_evm/src/rpc/blockscout.rs) |
| THORChain | [Node](../core/crates/gem_cosmos/src/rpc/client.rs) |
| MayaChain | [Node](../core/crates/gem_cosmos/src/rpc/client.rs) |
| Cosmos | [Node](../core/crates/gem_cosmos/src/rpc/client.rs) |
| Osmosis | [Node](../core/crates/gem_cosmos/src/rpc/client.rs) |
| Arbitrum | [Etherscan](../core/crates/gem_evm/src/rpc/etherscan.rs), [Ankr](../core/crates/gem_evm/src/rpc/ankr.rs), [Blockscout](../core/crates/gem_evm/src/rpc/blockscout.rs) |
| TON | [Node](../core/crates/gem_ton/src/rpc/client.rs) |
| Tron | [TronGrid](../core/crates/gem_tron/src/rpc/trongrid/client.rs) |
| Dogecoin | [Node](../core/crates/gem_bitcoin/src/rpc/client.rs) |
| Dash | [Node](../core/crates/gem_bitcoin/src/rpc/client.rs) |
| Zcash | [Node](../core/crates/gem_bitcoin/src/rpc/client.rs) |
| Optimism | [Ankr](../core/crates/gem_evm/src/rpc/ankr.rs), [Blockscout](../core/crates/gem_evm/src/rpc/blockscout.rs) |
| Aptos | [Node](../core/crates/gem_aptos/src/rpc/client.rs) |
| Base | [Ankr](../core/crates/gem_evm/src/rpc/ankr.rs), [Blockscout](../core/crates/gem_evm/src/rpc/blockscout.rs) |
| Avalanche C-Chain | [Ankr](../core/crates/gem_evm/src/rpc/ankr.rs) |
| Sui | [Sui GraphQL](../core/crates/gem_sui/src/rpc/indexer/mod.rs) |
| XRP Ledger | [Node](../core/crates/gem_xrp/src/rpc/client.rs) |
| opBNB | Unsupported |
| Fantom | [Ankr](../core/crates/gem_evm/src/rpc/ankr.rs) |
| Gnosis | [Ankr](../core/crates/gem_evm/src/rpc/ankr.rs), [Blockscout](../core/crates/gem_evm/src/rpc/blockscout.rs) |
| Celestia | [Node](../core/crates/gem_cosmos/src/rpc/client.rs) |
| Injective | [Node](../core/crates/gem_cosmos/src/rpc/client.rs) |
| Sei | [Node](../core/crates/gem_cosmos/src/rpc/client.rs) |
| Sei EVM | Unsupported |
| Manta | Unsupported |
| Blast | Unsupported |
| Noble | [Node](../core/crates/gem_cosmos/src/rpc/client.rs) |
| ZKsync | [ZKsync Explorer](../core/crates/gem_evm/src/rpc/etherscan.rs), [Alchemy](../core/crates/gem_evm/src/rpc/alchemy.rs) |
| Linea | [Ankr](../core/crates/gem_evm/src/rpc/ankr.rs) |
| Mantle | Unsupported |
| Celo | [Etherscan](../core/crates/gem_evm/src/rpc/etherscan.rs), [Blockscout](../core/crates/gem_evm/src/rpc/blockscout.rs), [Alchemy](../core/crates/gem_evm/src/rpc/alchemy.rs) |
| NEAR | [FastNear](../core/crates/gem_near/src/rpc/indexer/mod.rs) |
| World Chain | [Etherscan](../core/crates/gem_evm/src/rpc/etherscan.rs), [Blockscout](../core/crates/gem_evm/src/rpc/blockscout.rs), [Alchemy](../core/crates/gem_evm/src/rpc/alchemy.rs) |
| Stellar | [Node](../core/crates/gem_stellar/src/rpc/client.rs) |
| Sonic | Unsupported |
| Algorand | [Algorand Indexer](../core/crates/gem_algorand/src/rpc/indexer/mod.rs) |
| Polkadot | [Subscan](../core/crates/gem_polkadot/src/rpc/indexer/mod.rs) |
| Plasma | Unsupported |
| Cardano | [Node](../core/crates/gem_cardano/src/rpc/client.rs) |
| Abstract | Unsupported |
| Berachain | [Etherscan](../core/crates/gem_evm/src/rpc/etherscan.rs), [Alchemy](../core/crates/gem_evm/src/rpc/alchemy.rs) |
| Ink | [Blockscout](../core/crates/gem_evm/src/rpc/blockscout.rs), [Alchemy](../core/crates/gem_evm/src/rpc/alchemy.rs) |
| Unichain | [Etherscan](../core/crates/gem_evm/src/rpc/etherscan.rs), [Blockscout](../core/crates/gem_evm/src/rpc/blockscout.rs), [Alchemy](../core/crates/gem_evm/src/rpc/alchemy.rs) |
| Hyperliquid | [Etherscan](../core/crates/gem_evm/src/rpc/etherscan.rs), [Alchemy](../core/crates/gem_evm/src/rpc/alchemy.rs) |
| HyperCore | [Node](../core/crates/gem_hypercore/src/provider/transactions.rs) |
| Monad | [Etherscan](../core/crates/gem_evm/src/rpc/etherscan.rs), [Alchemy](../core/crates/gem_evm/src/rpc/alchemy.rs) |
| X Layer | [Ankr](../core/crates/gem_evm/src/rpc/ankr.rs) |
| Robinhood Chain | [Blockscout](../core/crates/gem_evm/src/rpc/blockscout.rs), [Alchemy](../core/crates/gem_evm/src/rpc/alchemy.rs) |
| Stable | Unsupported |
| Tempo | Unsupported |
| Arc | [Blockscout](../core/crates/gem_evm/src/rpc/blockscout.rs), [Alchemy](../core/crates/gem_evm/src/rpc/alchemy.rs) |

<sub>Reviewed 2026-09-17. External method references: [Blockscout PRO chains](https://docs.blockscout.com/devs/pro-api) · [Blockscout transactions](https://docs.blockscout.com/api-reference/get-address-transactions) · [Blockscout token transfers](https://docs.blockscout.com/api-reference/get-address-token-transfers) · [Blockscout token balances](https://docs.blockscout.com/api-reference/get-all-tokens-balances-for-the-address) · [Ankr Advanced API](https://www.ankr.com/docs/advanced-api/overview/) · [Etherscan transactions](https://docs.etherscan.io/api-reference/endpoint/txlist) · [Etherscan token transfers](https://docs.etherscan.io/api-reference/endpoint/tokentx) · [Etherscan chains](https://docs.etherscan.io/supported-chains) · [ZKsync Explorer API](https://docs.zksync.io/zksync-era/tooling/block-explorers) · [Alchemy Transfers API](https://www.alchemy.com/docs/reference/transfers-api-quickstart) · [Sui GraphQL](https://docs.sui.io/develop/accessing-data/graphql/graphql-rpc) · [TronGrid account transactions](https://developers.tron.network/reference/get-transaction-info-by-account-address) · [TronGrid TRC-20 transactions](https://developers.tron.network/reference/get-trc20-transaction-info-by-account-address) · [Algorand Indexer](https://dev.algorand.co/reference/rest-api/indexer/).</sub>

## Transaction history

What Core records from each chain's history, by transaction type, and what a failed transaction becomes. A failed transaction that keeps the request is recorded with the type, asset, amount and recipient the wallet sent, and only the sender lists it; a failed swap shows the least it would have accepted. Rows marked PR describe the open pull request named under the table.

| Chains | Transfer | Swap | Stake | Approval | NFT | Failed | Core mapping |
| --- | :---: | :---: | :---: | :---: | :---: | --- | --- |
| Bitcoin, Bitcoin Cash, Litecoin, Dogecoin, Dash, Zcash | ✅ | ❌ | ➖ | ➖ | ➖ | Never in a block | [Bitcoin](../core/crates/gem_bitcoin/src/provider/transactions_mapper.rs) |
| Cardano | ✅ | ➖ | ➖ | ➖ | ➖ | Never in a block | [Cardano](../core/crates/gem_cardano/src/provider/transactions_mapper.rs) |
| EVM chains | ✅ | ✅ | ❌ | ✅ | ✅ | Keeps the request; NFT transfers, Earn, BNB Chain and Monad staking, Aerodrome, Mayan and CoW swaps become a contract call | [EVM](../core/crates/gem_evm/src/rpc/mapper.rs) |
| Ethereum | ✅ | ✅ | ✅ | ✅ | ✅ | Keeps the request, Everstake stake and unstake included | [EVM](../core/crates/gem_evm/src/rpc/mapper.rs) |
| Solana | ✅ | ✅ | ✅ | ❌ | ✅ | Keeps the request (PR); exact-out and CPI-only swaps become a contract call | [Solana](../core/crates/gem_solana/src/provider/transaction_mapper.rs) |
| Tron | ✅ | ❌ | ✅ | ✅ | ➖ | Keeps the request; swaps become a contract call | [Tron](../core/crates/gem_tron/src/provider/transactions_mapper.rs) |
| TON | ✅ | ✅ | ➖ | ➖ | ✅ | Keeps the request (PR); NFT transfers dropped, multi-hop swaps become a contract call | [TON](../core/crates/gem_ton/src/provider/transactions_mapper.rs) |
| Stellar | ✅ | ✅ | ➖ | ➖ | ➖ | Keeps the request | [Stellar](../core/crates/gem_stellar/src/provider/transactions_mapper.rs) |
| XRP Ledger | ✅ | ✅ | ➖ | ➖ | ➖ | Keeps the request | [XRP](../core/crates/gem_xrp/src/provider/transactions_mapper.rs) |
| NEAR | ✅ | ❌ | ➖ | ➖ | ➖ | Keeps the request | [NEAR](../core/crates/gem_near/src/rpc/mapper/fungible_token.rs) |
| Polkadot | ✅ | ❌ | ➖ | ➖ | ➖ | Keeps the request; `transferAll` dropped | [Polkadot](../core/crates/gem_polkadot/src/provider/transactions_mapper.rs) |
| Aptos | ✅ | ✅ | ✅ | ➖ | ➖ | Dropped | [Aptos](../core/crates/gem_aptos/src/provider/transactions_mapper.rs) |
| Sui | ✅ | ✅ | ✅ | ➖ | ➖ | Dropped | [Sui](../core/crates/gem_sui/src/provider/transactions_mapper.rs) |
| Cosmos chains | ✅ | ❌ | ✅ | ➖ | ➖ | Dropped | [Cosmos](../core/crates/gem_cosmos/src/provider/transactions_mapper.rs) |
| Algorand | ✅ | ➖ | ➖ | ➖ | ➖ | Never in a block | [Algorand](../core/crates/gem_algorand/src/provider/transactions_mapper.rs) |
| HyperCore | ❌ | ✅ | ❌ | ➖ | ➖ | Never in a block: only fills are indexed | [HyperCore](../core/crates/gem_hypercore/src/provider/transactions_mapper.rs) |

<sub>Reviewed 2026-12-26. ❌ = the wallet supports the action on this chain, but history records it as a contract call or not at all. PR: Solana is [#2251](https://github.com/gemwalletcom/wallet/pull/2251), TON is [#2254](https://github.com/gemwalletcom/wallet/pull/2254); on main a failed Solana stake keeps zero value and a failed TON jetton transfer or swap is dropped.</sub>

## Multi-transfer transactions

One transaction can pay several recipients. Core keeps one record per hash with every transfer in `TransactionAssetTransfersMetadata`, each wallet sees only its own transfer, and storage keeps only the transfers to or from subscribed addresses. UTXO chains list their recipients as outputs instead. The exchange column lists the exchanges whose withdrawals were seen using that shape.

| Chains | Shape | Exchanges seen sending it | Status | Core mapping |
| --- | --- | --- | :---: | --- |
| Bitcoin | Outputs to several addresses | Binance, OKX, Bybit, KuCoin, Gate, Bitget, HTX | ✅ | [UTXO projection](../core/crates/primitives/src/transaction.rs) |
| Litecoin | Outputs to several addresses | Binance, OKX, Bybit, KuCoin, Gate | ✅ | [UTXO projection](../core/crates/primitives/src/transaction.rs) |
| Dogecoin | Outputs to several addresses | OKX, Gate, HTX, Bybit, occasionally | ✅ | [UTXO projection](../core/crates/primitives/src/transaction.rs) |
| Bitcoin Cash, Dash, Zcash | Outputs to several addresses | Not sampled | ✅ | [UTXO projection](../core/crates/primitives/src/transaction.rs) |
| Cardano | Outputs to several addresses | None seen | ✅ | [Cardano](../core/crates/gem_cardano/src/provider/transactions_mapper.rs) |
| EVM chains | ERC-20 transfers from the sender, its payout contract or its smart account | Coinbase on Ethereum and Base; Binance on Ethereum, Base, Polygon and Arbitrum; MEXC on Ethereum. None seen on BNB Chain | ✅ | [EVM](../core/crates/gem_evm/src/rpc/mapper.rs) |
| Ethereum, Base | Native coin paid by a contract's internal calls | Coinbase, for single withdrawals too | ❌ | [EVM](../core/crates/gem_evm/src/rpc/mapper.rs) |
| Solana | Several System transfers, or several SPL token transfers | Binance (45% of its withdrawals), Bitget | ✅ | [Solana](../core/crates/gem_solana/src/provider/transaction_mapper.rs) |
| Tron | A contract paying several TRC-20 transfers | None seen | ❌ | [Tron](../core/crates/gem_tron/src/provider/transactions_mapper.rs) |
| TON | One wallet message per recipient, including highload wallets | Binance, Bybit, MEXC, Bitget | ✅ | [TON](../core/crates/gem_ton/src/provider/transactions_mapper.rs) |
| Polkadot | `utility.batch`, `batchAll` or `forceBatch` of balance transfers | Binance and one unlabeled exchange | ✅ | [Polkadot](../core/crates/gem_polkadot/src/provider/transactions_mapper.rs) |
| Aptos | `batch_transfer_fungible_assets` | Binance, for single withdrawals too | ✅ | [Aptos](../core/crates/gem_aptos/src/provider/transactions_mapper.rs) |
| Sui | One programmable transaction paying several recipients | Binance, OKX, Bybit | ✅ | [Sui](../core/crates/gem_sui/src/provider/transactions_mapper.rs) |
| NEAR | Several NEP-141 transfers | None seen | ✅ | [NEAR](../core/crates/gem_near/src/rpc/mapper/fungible_token.rs) |
| Stellar | Several payment operations | None seen; payout apps and custodians use it | ✅ | [Stellar](../core/crates/gem_stellar/src/provider/transactions_mapper.rs) |
| Cosmos chains | `MsgMultiSend`, or several `MsgSend` | None seen | ❌ | [Cosmos](../core/crates/gem_cosmos/src/provider/transactions_mapper.rs) |
| XRP Ledger | Batch, where each inner payment has its own hash | None seen | ➖ | [XRP](../core/crates/gem_xrp/src/provider/transactions_mapper.rs) |
| Algorand | Groups, where each member has its own id | None seen | ➖ | [Algorand](../core/crates/gem_algorand/src/provider/transactions_mapper.rs) |

<sub>Reviewed 2026-11-28. Exchanges: the latest outgoing transactions of the publicly labeled hot wallets of Binance, Coinbase, OKX, Bybit, Kraken, Bitget, KuCoin, Gate, MEXC, HTX, Upbit and Crypto.com, sampled on each chain where a label exists. "None seen" means no sampled wallet sent that shape.</sub>

## Swap providers

These tables compare implemented coverage with provider-advertised support across Gem’s supported chains. Coverage requires at least one supported asset on a chain; individual tokens and routes may be unavailable.

### On-chain providers

| Provider | Core coverage | Core chains | Coverage difference | References |
| --- | :---: | --- | --- | --- |
| [Uniswap v3](../core/crates/swapper/src/uniswap/v3/provider.rs) | 16/57 | Ethereum, Optimism, Arbitrum, Polygon, Avalanche C-Chain, Base, BNB Chain, ZKsync, Celo, World Chain, Unichain, Monad, X Layer, Stable, Robinhood Chain, Arc | Missing: Tempo; Core-only relative to the current official list: Stable; 🪦 Blast | <sub>[code](../core/crates/gem_evm/src/uniswap/deployment/v3.rs) · [current deployments](https://developers.uniswap.org/docs/protocols/v3/deployments) · [Blast sunset](https://developers.uniswap.org/docs/changelog/active-notifications/sunset-of-blast-support) · [Stable deployment](https://swap.stable.xyz/deployments)</sub> |
| [Uniswap v4](../core/crates/swapper/src/uniswap/v4/provider.rs) | 17/57 | Ethereum, Optimism, Arbitrum, Polygon, Avalanche C-Chain, Base, BNB Chain, Linea, World Chain, Unichain, Celo, Monad, Ink, X Layer, Robinhood Chain, Tempo, Arc | ➖; 🪦 Blast | <sub>[code](../core/crates/gem_evm/src/uniswap/deployment/v4.rs) · [deployments](https://github.com/Uniswap/contracts/blob/main/deployments/index.md)</sub> |
| [Pancake v3](../core/crates/swapper/src/uniswap/v3/provider.rs) | 9/57 | Ethereum, BNB Chain, opBNB, Arbitrum, Linea, Base, ZKsync, Monad, Robinhood Chain | ➖ | <sub>[code](../core/crates/gem_evm/src/uniswap/deployment/v3.rs) · [v3 router deployments](https://developer.pancake.xyz/contracts/universal-router/addresses)</sub> |
| [Uniswap v2](../core/crates/swapper/src/uniswap/v3/provider.rs) | 4/57 | Ethereum, Robinhood Chain, Base, Polygon | Missing: Unichain, Arbitrum, Avalanche C-Chain, BNB Chain, Optimism, World Chain, Monad, X Layer, Tempo, Hyperliquid; tokens that take a fee on transfer are not routed | <sub>[code](../core/crates/gem_evm/src/uniswap/deployment/v3.rs) · [v2 deployments](https://developers.uniswap.org/docs/protocols/v2/deployments)</sub> |
| [Pancake v2](../core/crates/swapper/src/uniswap/v3/provider.rs) | 1/57 | BNB Chain | Missing: Ethereum, ZKsync, Arbitrum, Linea, Base, opBNB, Monad, Robinhood Chain; tokens that take a fee on transfer are not routed | <sub>[code](../core/crates/gem_evm/src/uniswap/deployment/v3.rs) · [v2 addresses](https://developer.pancake.xyz/contracts/v2/addresses)</sub> |
| [OKX DEX](../core/crates/swapper/src/okx/provider.rs) | 20/57 | Solana, Ethereum, BNB Chain, Polygon, Arbitrum, Optimism, Base, Avalanche C-Chain, Fantom, Manta, ZKsync, Linea, Mantle, Plasma, Hyperliquid, Sonic, Unichain, Monad, X Layer, Robinhood Chain | Missing: Sui, TON; Tron is served by SunSwap; 🪦 Blast | <sub>[code](../core/crates/swapper/src/okx/provider.rs) · [chains API](https://web3.okx.com/onchainos/dev-docs-v5/dex-api/dex-get-aggregator-supported-chains)</sub> |
| [Oku](../core/crates/swapper/src/uniswap/v3/provider.rs) | 5/57 | Sonic, Mantle, Gnosis, Plasma, Sei EVM | Not assigned to Oku in Core: Ethereum, Optimism, Arbitrum, Polygon, ZKsync, Base, BNB Chain, Avalanche C-Chain, Blast, Linea, Celo, Manta, Unichain, World Chain, Monad | <sub>[code](../core/crates/gem_evm/src/uniswap/deployment/v3.rs) · [deployments](https://docs.oku.trade/home/extra-information/deployed-contracts)</sub> |
| [Aerodrome](../core/crates/swapper/src/uniswap/v3/provider.rs) | 1/57 | Base | ➖ | <sub>[code](../core/crates/gem_evm/src/uniswap/deployment/v3.rs) · [contracts](https://aerodrome.finance/security)</sub> |
| [Aero](../core/crates/swapper/src/uniswap/aero/provider.rs) | 5/57 | Base, Optimism, Ink, Robinhood Chain, Arc | Missing: Ethereum, Arbitrum; Slipstream v3 pools on tick spacings 1, 10, 50, 100 and 200, direct or in two hops through a base token, whichever pays more | <sub>[code](../core/crates/gem_evm/src/uniswap/deployment/aero.rs) · [pool contracts](https://github.com/dromos-labs/metadex-slipstream-public/tree/main/deployment-addresses) · [Metarouter](https://github.com/dromos-labs/metadex-public/tree/main/deployment-addresses)</sub> |
| [Jupiter](../core/crates/swapper/src/jupiter/provider.rs) | 1/57 | Solana | ➖ | <sub>[code](../core/crates/swapper/src/jupiter/provider.rs) · [quote API](https://developers.jup.ag/docs/swap/v1/get-quote)</sub> |
| [Orca](../core/crates/swapper/src/orca/protocol.rs) | 1/57 | Solana | Whirlpools on the 9 most-used fee tiers, including adaptive fees, between SOL, SPL and Token-2022 tokens, direct or in two hops through SOL or USDC using the deepest pool of each leg, whichever pays more; quotes are net of token transfer fees; tokens with a transfer hook program are not routed | <sub>[code](../core/crates/swapper/src/orca/protocol.rs) · [Whirlpool program](https://github.com/orca-so/whirlpools/tree/main/programs/whirlpool)</sub> |
| [Raydium CLMM](../core/crates/swapper/src/raydium_clmm/protocol.rs) | 1/57 | Solana | Concentrated-liquidity pools on the 8 most-used fee tiers, including dynamic fees and limit orders, between SOL, SPL and Token-2022 tokens, direct or in two hops through SOL or USDC using the deepest pool of each leg, whichever pays more; a route that does not fit in one transaction falls back to the next best; quotes are net of token transfer fees; tokens with a transfer hook program are not routed | <sub>[code](../core/crates/swapper/src/raydium_clmm/protocol.rs) · [CLMM program](https://github.com/raydium-io/raydium-clmm)</sub> |
| [Raydium CPMM](../core/crates/swapper/src/raydium_cpmm/protocol.rs) | 1/57 | Solana | Constant-product pools between SOL, SPL and Token-2022 tokens, direct only, on the 4 pools of a pair with the largest LP supply, including pools at any address; creator fees on either token are priced as the program does; quotes are net of token transfer fees; withdrawn pools and pools not open yet are not routed | <sub>[code](../core/crates/swapper/src/raydium_cpmm/protocol.rs) · [CP-Swap program](https://github.com/raydium-io/raydium-cp-swap)</sub> |
| [Raydium AMM v4](../core/crates/swapper/src/raydium_amm/protocol.rs) | 1/57 | Solana | Constant-product pools between SOL and SPL tokens, direct only, on the 4 pools of a pair with the largest LP supply; pools that are not open yet or only allow deposits or withdrawals are not routed | <sub>[code](../core/crates/swapper/src/raydium_amm/protocol.rs) · [AMM program](https://github.com/raydium-io/raydium-amm)</sub> |
| [PumpSwap](../core/crates/swapper/src/pump_swap/protocol.rs) | 1/57 | Solana | The pool pump.fun creates when a coin graduates, for SPL and Token-2022 coins paired with SOL or USDC, direct only, priced with pump.fun's market-cap fee tiers; cashback coins, pools created by anyone else, and coins paired with another coin are not routed | <sub>[code](../core/crates/swapper/src/pump_swap/protocol.rs) · [PumpSwap program](https://github.com/pump-fun/pump-public-docs/blob/main/docs/PUMP_SWAP_README.md) · [v2 trades](https://github.com/pump-fun/pump-public-docs/blob/main/docs/instructions/PUMP_SWAP_TRADE_V2.md)</sub> |
| [Meteora DAMM v2](../core/crates/swapper/src/meteora_damm_v2/protocol.rs) | 1/57 | Solana | Constant-product pools, with a price range or compounding fees, between SOL, SPL and Token-2022 tokens, direct only, on the 4 deepest pools of a pair; time and market-cap fee schedules, dynamic fees and fees taken in either token are priced as the program does; quotes are net of token transfer fees; a pool inside its rate limiter's window is not routed | <sub>[code](../core/crates/swapper/src/meteora_damm_v2/protocol.rs) · [DAMM v2 program](https://github.com/MeteoraAg/damm-v2)</sub> |
| [Meteora DLMM](../core/crates/swapper/src/meteora_dlmm/protocol.rs) | 1/57 | Solana | Bin pairs between SOL, SPL and Token-2022 tokens, direct only, on the 4 pairs of a pair with the deepest reserves; base and volatility fees and limit orders are priced as Meteora's SDK does, across up to 3 bin arrays; quotes are net of token transfer fees; pairs needing the bitmap extension, disabled pairs and permissioned pairs before activation are not routed | <sub>[code](../core/crates/swapper/src/meteora_dlmm/protocol.rs) · [DLMM SDK](https://github.com/MeteoraAg/dlmm-sdk)</sub> |
| [Hyperion](../core/crates/swapper/src/hyperion/provider.rs) | 1/57 | Aptos | Concentrated-liquidity pools on all six fee tiers between APT and fungible-asset tokens, direct or in two hops through APT or USDC, whichever pays more; legacy coin types are not routed | <sub>[code](../core/crates/swapper/src/hyperion/provider.rs) · [contract integration](https://docs.hyperion.xyz/developer/via-contract)</sub> |
| [STON.fi v2](../core/crates/swapper/src/stonfi/provider.rs) | 1/57 | TON | ➖ | <sub>[code](../core/crates/swapper/src/stonfi/provider.rs) · [DEX API](https://docs.ston.fi/developer-section/dex/api/reference)</sub> |
| [DeDust](../core/crates/swapper/src/dedust/provider.rs) | 1/57 | TON | Volatile and stable pools between TON and jettons, direct or in two hops through TON or USDT, whichever pays more | <sub>[code](../core/crates/swapper/src/dedust/provider.rs) · [swaps](https://docs.dedust.io/docs/swaps) · [TL-B schemes](https://docs.dedust.io/reference/tlb-schemes)</sub> |
| [SunSwap v3](../core/crates/swapper/src/uniswap/sunswap/provider.rs) | 1/57 | Tron | v3 pools on all four fee tiers between TRX and TRC-20 tokens, direct or in two hops through WTRX or USDT, whichever pays more, through SUN's Universal Router; v1, v2 and v4 pools are not routed | <sub>[code](../core/crates/swapper/src/uniswap/sunswap/provider.rs) · [Universal Router](https://github.com/sun-protocol/sunswap-universal-router) · [v3 contracts](https://github.com/sun-protocol/sunswap-v3-contracts)</sub> |
| [Stellar DEX](../core/crates/swapper/src/stellar_dex/provider.rs) | 1/57 | Stellar | Path payments across the order books and liquidity pools, on the path Horizon finds that pays the most; a pair with neither XLM nor Circle's USDC on either side is not routed, because Gem's fee account can receive nothing else | <sub>[code](../core/crates/swapper/src/stellar_dex/provider.rs) · [strict-send paths](https://developers.stellar.org/docs/data/apis/horizon/api-reference/list-strict-send-payment-paths) · [path payments](https://developers.stellar.org/docs/learn/fundamentals/transactions/list-of-operations#path-payment-strict-send)</sub> |
| [XRP Ledger DEX](../core/crates/swapper/src/xrp_ledger/provider.rs) | 1/57 | XRP Ledger | The ledger's own order books and AMM pools, along the paths the node finds, between XRP, RLUSD and USDC; a pair needs XRP or RLUSD on the paying side, or XRP on the receiving side, for Gem's fee, so USDC to RLUSD is not routed | <sub>[code](../core/crates/swapper/src/xrp_ledger/provider.rs) · [path finding](https://xrpl.org/docs/references/http-websocket-apis/public-api-methods/path-and-order-book-methods/ripple_path_find) · [Batch](https://xrpl.org/docs/concepts/transactions/batch-transactions)</sub> |
| [Cetus CLMM](../core/crates/swapper/src/cetus_clmm/provider.rs) | 1/57 | Sui | ➖ | <sub>[code](../core/crates/swapper/src/cetus_clmm/provider.rs) · [Sui developer docs](https://cetus-1.gitbook.io/cetus-developer-docs)</sub> |
| [DeepBook v3](../core/crates/swapper/src/deepbook/provider.rs) | 1/57 | Sui | The order book pools DeepBook's registry holds, direct or in two hops through SUI or USDC, whichever pays more, with DeepBook's fee paid in the token sold, so no DEEP is needed | <sub>[code](../core/crates/swapper/src/deepbook/provider.rs) · [DeepBook v3 contracts](https://github.com/MystenLabs/deepbookv3)</sub> |

<sub>Additional OKX gap evidence: [Sui guide](https://web3.okx.com/onchainos/dev-docs-v5/dex-api/dex-use-swap-sui-quick-start) and [TON guide](https://web3.okx.com/onchainos/dev-docs-v5/dex-api/dex-use-swap-ton-quick-start).</sub>

### Cross-chain and bridge providers

| Provider | Mode | Core coverage | Core chains | Coverage difference | References |
| --- | --- | :---: | --- | --- | --- |
| [NEAR Intents](../core/crates/swapper/src/near_intents/provider.rs) | Omnichain | 29/57 | NEAR, Ethereum, Bitcoin, Solana, Sui, Arbitrum, Base, Optimism, Avalanche C-Chain, BNB Chain, Polygon, TON, Tron, Dogecoin, Dash, XRP Ledger, Cardano, Berachain, Aptos, Zcash, Gnosis, Stellar, Litecoin, Bitcoin Cash, Monad, X Layer, Plasma, Robinhood Chain, HyperCore (spot USDC source only) | HyperCore destination unsupported: payouts credit perps; 🪦 Abstract | <sub>[code](../core/crates/swapper/src/near_intents/assets.rs) · [live token API](https://1click.chaindefuser.com/v0/tokens) · [HyperCore deposits](https://docs.near-intents.org/integration/distribution-channels/1click-api/hyperliquid)</sub> |
| [Relay](../core/crates/swapper/src/relay/provider.rs) | Omnichain | 31/57 | Bitcoin, Ethereum, BNB Chain, Base, Arbitrum, Optimism, Polygon, Avalanche C-Chain, Linea, ZKsync, Hyperliquid, Berachain, Manta, Sonic, Celo, Stable, Robinhood Chain, X Layer, Gnosis, Mantle, World Chain, Ink, Unichain, Monad, Plasma, Tempo, Arc, Tron, Solana, TON, XRP Ledger | Missing: HyperCore; 🪦 Blast, Abstract | <sub>[code](../core/crates/swapper/src/relay/asset.rs) · [live chains API](https://api.relay.link/chains)</sub> |
| [Across](../core/crates/swapper/src/across/provider.rs) | Bridge | 19/57 | Ethereum, Optimism, Polygon, Arbitrum, Avalanche C-Chain, Base, Hyperliquid, Linea, ZKsync, World Chain, Ink, Unichain, Monad, BNB Chain, Plasma, Robinhood Chain, Tron, Arc, Tempo | Missing: Solana, HyperCore; 🪦 Blast | <sub>[code](../core/crates/gem_evm/src/across/deployment.rs) · [chains and contracts](https://docs.across.to/chains-and-contracts) · [live chains API](https://app.across.to/api/swap/chains)</sub> |
| [THORChain](../core/crates/swapper/src/thorchain/provider.rs) | Omnichain | 14/57 | Dogecoin, THORChain, Ethereum, Cosmos, Bitcoin, Bitcoin Cash, Litecoin, BNB Chain, Avalanche C-Chain, Base, XRP Ledger, Tron, Solana, Zcash | ➖ | <sub>[code](../core/crates/swapper/src/thorchain/chain.rs) · [supported chains](https://dev.thorchain.org/concepts/querying-thorchain.html) · [live inbound-address API](https://gateway.liquify.com/chain/thorchain_api/thorchain/inbound_addresses)</sub> |
| [Mayan](../core/crates/swapper/src/mayan/provider.rs) | Cross-chain | 14/57 | Ethereum, Solana, Sui, BNB Chain, Base, Polygon, Avalanche C-Chain, Arbitrum, Optimism, Linea, Unichain, Monad, Hyperliquid, HyperCore (spot USDC destination only) | Missing: HyperCore as source | <sub>[code](../core/crates/swapper/src/mayan/asset.rs) · [quote API](https://docs.mayan.finance/integration/quote-api) · [live configuration](https://sia.mayan.finance/v10/init)</sub> |
| [Chainflip](../core/crates/swapper/src/chainflip/provider.rs) | Omnichain | 7/57 | Bitcoin (destination only), Polkadot, Ethereum, Solana, Tron, Arbitrum, BNB Chain | Missing: Polkadot USDC and USDT (Gem has no Polkadot tokens) | <sub>[asset mapping](../core/crates/swapper/src/chainflip/client/model.rs) · [route support](../core/crates/swapper/src/chainflip/provider.rs) · [Broker quotes and assets](https://docs.chainflip.io/brokers/javascript-sdk/functions) · [supported chains](https://docs.chainflip.io/protocol/supported-chains-assets/chains-assets)</sub> |
| [Swaps.xyz](../core/crates/swapper/src/swaps_xyz/provider.rs) | Cross-chain | 11/57 | Algorand, Stellar, Cardano, TON, Zcash, NEAR, Cosmos, Osmosis, Aptos, Sui, XRP Ledger | Native assets only | <sub>[code](../core/crates/swapper/src/swaps_xyz/provider.rs) · [API introduction](https://docs.swaps.xyz/)</sub> |
| [Bridgers](../core/crates/swapper/src/bridgers/provider.rs) | Cross-chain | 21/57 | BNB Chain, Polygon, Arbitrum, Avalanche C-Chain, Optimism, Base, Mantle, Linea, X Layer, Sonic, Robinhood Chain, Hyperliquid, Stable, Arc, TON, XRP Ledger, Ethereum (destination only), Solana (destination only), Bitcoin (destination only), Litecoin (destination only), Dogecoin (destination only) | Missing: Ethereum as source, Unichain (routers unverified), ZKsync (gas limits unverified), Tron, Sui, Aptos, Bitcoin Cash | <sub>[code](../core/crates/swapper/src/bridgers/asset.rs) · [live token API](https://api.bridgers.xyz/api/exchangeRecord/getToken)</sub> |
| [Hyperliquid](../core/crates/swapper/src/hyperliquid/provider/bridge.rs) | Bridge | 2/57 | HyperCore, Hyperliquid | ➖ | <sub>[code](../core/crates/swapper/src/hyperliquid/provider/bridge.rs) · [Core ↔ EVM transfers](https://hyperliquid.gitbook.io/hyperliquid-docs/for-developers/hyperevm/hypercore-less-than-greater-than-hyperevm-transfers)</sub> |

### Provider behavior

| Provider | Type | Amount | Slippage | Status tracking | Vault discovery |
| --- | --- | --- | --- | :---: | :---: |
| [Uniswap v3](../core/crates/swapper/src/uniswap/v3/provider.rs) | On-chain | Fixed | Exact | ➖ | ➖ |
| [Uniswap v4](../core/crates/swapper/src/uniswap/v4/provider.rs) | On-chain | Fixed | Exact | ➖ | ➖ |
| [Pancake v3](../core/crates/swapper/src/uniswap/v3/provider.rs) | On-chain | Fixed | Exact | ➖ | ➖ |
| [Uniswap v2](../core/crates/swapper/src/uniswap/v3/provider.rs) | On-chain | Fixed | Exact | ➖ | ➖ |
| [Pancake v2](../core/crates/swapper/src/uniswap/v3/provider.rs) | On-chain | Fixed | Exact | ➖ | ➖ |
| [OKX DEX](../core/crates/swapper/src/okx/provider.rs) | On-chain | Flexible | Auto | ➖ | ➖ |
| [Oku](../core/crates/swapper/src/uniswap/v3/provider.rs) | On-chain | Fixed | Exact | ➖ | ➖ |
| [Aerodrome](../core/crates/swapper/src/uniswap/v3/provider.rs) | On-chain | Fixed | Exact | ➖ | ➖ |
| [Aero](../core/crates/swapper/src/uniswap/aero/provider.rs) | On-chain | Fixed | Exact | ➖ | ➖ |
| [Jupiter](../core/crates/swapper/src/jupiter/provider.rs) | On-chain | Fixed | Exact | ➖ | ➖ |
| [Orca](../core/crates/swapper/src/orca/protocol.rs) | On-chain | Fixed | Exact | ➖ | ➖ |
| [Raydium CLMM](../core/crates/swapper/src/raydium_clmm/protocol.rs) | On-chain | Fixed | Exact | ➖ | ➖ |
| [Raydium CPMM](../core/crates/swapper/src/raydium_cpmm/protocol.rs) | On-chain | Fixed | Exact | ➖ | ➖ |
| [Raydium AMM v4](../core/crates/swapper/src/raydium_amm/protocol.rs) | On-chain | Fixed | Exact | ➖ | ➖ |
| [PumpSwap](../core/crates/swapper/src/pump_swap/protocol.rs) | On-chain | Fixed | Exact | ➖ | ➖ |
| [Meteora DAMM v2](../core/crates/swapper/src/meteora_damm_v2/protocol.rs) | On-chain | Fixed | Exact | ➖ | ➖ |
| [Meteora DLMM](../core/crates/swapper/src/meteora_dlmm/protocol.rs) | On-chain | Fixed | Exact | ➖ | ➖ |
| [Hyperion](../core/crates/swapper/src/hyperion/provider.rs) | On-chain | Fixed | Exact | ➖ | ➖ |
| [STON.fi v2](../core/crates/swapper/src/stonfi/provider.rs) | On-chain | Fixed | Exact | ➖ | ➖ |
| [DeDust](../core/crates/swapper/src/dedust/provider.rs) | On-chain | Fixed | Exact | ➖ | ➖ |
| [SunSwap v3](../core/crates/swapper/src/uniswap/sunswap/provider.rs) | On-chain | Fixed | Exact | ➖ | ➖ |
| [Stellar DEX](../core/crates/swapper/src/stellar_dex/provider.rs) | On-chain | Fixed | Exact | ➖ | ➖ |
| [XRP Ledger DEX](../core/crates/swapper/src/xrp_ledger/provider.rs) | On-chain | Fixed | Exact | ➖ | ➖ |
| [Cetus CLMM](../core/crates/swapper/src/cetus_clmm/provider.rs) | On-chain | Fixed | Exact | ➖ | ➖ |
| [DeepBook v3](../core/crates/swapper/src/deepbook/provider.rs) | On-chain | Fixed | Exact | ➖ | ➖ |
| [NEAR Intents](../core/crates/swapper/src/near_intents/provider.rs) | Omnichain | Flexible | Exact | ✅ | ✅ |
| [Relay](../core/crates/swapper/src/relay/provider.rs) | Omnichain | Flexible from Bitcoin; fixed otherwise | Auto | ✅ | ✅ |
| [Across](../core/crates/swapper/src/across/provider.rs) | Bridge | Fixed | Exact | ✅ | ✅ |
| [THORChain](../core/crates/swapper/src/thorchain/provider.rs) | Omnichain | Fixed from EVM; flexible otherwise | Exact | ✅ | ✅ |
| [Mayan](../core/crates/swapper/src/mayan/provider.rs) | Cross-chain | Fixed | Auto | ✅ | ✅ |
| [Chainflip](../core/crates/swapper/src/chainflip/provider.rs) | Omnichain | Fixed | Exact | ✅ | ✅ |
| [Swaps.xyz](../core/crates/swapper/src/swaps_xyz/provider.rs) | Cross-chain | Fixed | Exact | ✅ | ✅ (quoted address) |
| [Bridgers](../core/crates/swapper/src/bridgers/provider.rs) | Cross-chain | Fixed | Exact | ✅ (sender records) | ✅ (router allowlist) |
| [Hyperliquid](../core/crates/swapper/src/hyperliquid/provider/bridge.rs) | Bridge | Flexible | Exact | ➖ (assumed complete) | ➖ |

<sub>Sources: [provider modes and slippage](../core/crates/swapper/src/models.rs), [amount-mode implementations](../core/crates/swapper/src), and [active provider registry](../core/crates/swapper/src/swapper.rs).</sub>

On-chain swaps use normal transaction tracking; cross-chain providers may also track route completion.

`Omnichain` providers may be eligible for selected same-chain routes as well as cross-chain routes. Chainflip allows same-chain swaps on Tron (USDT ↔ TRX), subject to broker liquidity. `Bridge` and `Cross-chain` providers require different source and destination chains.

<sub>Reviewed 2026-09-02. Source: [active swap providers](../core/crates/swapper/src/swapper.rs). Panora, Maya, Squid and Wagmi are inactive.</sub>

### Swap refunds

What each cross-chain provider sends back when a swap does not go through, and what Core records of it. A refund belongs to its swap, so the transfer that brings it is hidden rather than listed as a second transaction. ✅ = recorded, 🏗️ = the provider reports it but Core does not record it yet, ❌ = the provider does not report it. `minimum` = the provider keeps only the least the swap would accept, not the quoted amount.

| Provider | What comes back | Refunded shows when | Swap pair | Refund asset | Refund amount | Refund transaction | Own transfer hidden | Core mapping |
| --- | --- | --- | :---: | :---: | :---: | :---: | :---: | --- |
| Relay | The asset paid or the one Relay had already swapped it into, usually USDC, on the source network | Relay reports the refund | ✅ | 🏗️ | 🏗️ | 🏗️ | ✅ | [Relay](../core/crates/swapper/src/relay/mapper.rs) |
| NEAR Intents | The asset paid, on the source network; rarely a part beside the payout | NEAR Intents reports the refund | ✅ | 🏗️ | 🏗️ | 🏗️ | ✅ | [NEAR Intents](../core/crates/swapper/src/near_intents/provider.rs) |
| THORChain | The asset paid less the network fee, on the source network; whole, or a part beside the payout | THORChain has sent the funds back | 🏗️ minimum | 🏗️ | 🏗️ | 🏗️ | ✅ | [THORChain](../core/crates/swapper/src/thorchain/swap_mapper.rs) |
| Chainflip | The asset paid less fees, on the source network; whole, or a part beside the payout | Chainflip reports the refund | 🏗️ minimum | 🏗️ | 🏗️ | 🏗️ | 🏗️ | [vault](../core/crates/swapper/src/chainflip/client/model.rs) · [broker](../core/crates/swapper/src/chainflip/broker/status.rs) |
| Mayan Swift | The asset paid or the one the order held, on the source network | Mayan reports the refund or cancels the order; a canceled order carries no refund (🏗️) | ✅ minimum | 🏗️ | 🏗️ | 🏗️ | ✅ | [Mayan](../core/crates/swapper/src/mayan/mapper.rs) |
| Mayan MCTP | USDC on the destination network | Mayan reports the refund | ✅ minimum | 🏗️ | 🏗️; Fast MCTP reports less than arrives | 🏗️ | ✅ | [Mayan](../core/crates/swapper/src/mayan/mapper.rs) |
| Across | The asset paid, on the source network; ETH comes back as WETH | The fill deadline passes, about an hour before the funds arrive (🏗️) | ✅ | 🏗️ | 🏗️ | 🏗️ | ✅ | [Across](../core/crates/swapper/src/across/status.rs) |
| Bridgers | The asset paid, on the source network | Bridgers reports the refund | ✅ | 🏗️ | 🏗️ | 🏗️ | ✅ | [Bridgers](../core/crates/swapper/src/bridgers/model/records.rs) |
| Swaps.xyz | Not reported; funds return on the source network | Swaps.xyz reports the refund | 🏗️ | ❌ | ❌ | 🏗️ | 🏗️ | [Swaps.xyz](../core/crates/swapper/src/swaps_xyz/provider.rs) |
| Squid | Not reported | Squid reports the refund | ❌ | ❌ | ❌ | ❌ | ⚪ | [Squid](../core/crates/swapper/src/squid/provider.rs) |
| Hyperliquid | ➖ | Never: the bridge is assumed complete | ➖ | ➖ | ➖ | ➖ | ➖ | [Hyperliquid](../core/crates/swapper/src/hyperliquid/provider/bridge.rs) |

<sub>Reviewed 2026-12-28 against live refunds of Relay, NEAR Intents, THORChain, Chainflip, Mayan and Across. Bridgers was read from a test response and Swaps.xyz from its documentation; no live refund of either was found. A swap that pays out a part and refunds the rest usually shows as completed, without the refund. Hidden transfers follow each provider's list of sending addresses and were confirmed on the network for Relay only. Squid takes no new swaps, only earlier ones are tracked. Mayan's pair is missing when its answer has no minimum or Core does not know the token's decimals.</sub>

## Fiat exchange rates

CoinGecko and CoinMarketCap provide USD-based rates with a provider assigned per currency. BYN, KZT, UZS, EGP, KES, COP, MAD, GHS, and PEN require app 2.114.32+ and remain disabled pending rollout.

## Fiat providers

All providers below are active except Fonbnk, which stays disabled until the app release that knows it has rolled out. Order lookup and webhooks provide payment-status updates.

| Provider | Buy quotes | Sell quotes | Asset catalog | Countries | Checkout | Webhooks | Order lookup |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| [MoonPay](../core/crates/fiat/src/providers/moonpay/provider.rs) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ❌ |
| [Mercuryo](../core/crates/fiat/src/providers/mercuryo/provider.rs) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ❌ |
| [Transak](../core/crates/fiat/src/providers/transak/provider.rs) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ❌ |
| [Banxa](../core/crates/fiat/src/providers/banxa/provider.rs) | ✅ | ❌ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Paybis](../core/crates/fiat/src/providers/paybis/provider.rs) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ❌ |
| [Cash App / Flashnet](../core/crates/fiat/src/providers/flashnet/provider.rs) | ✅ | ❌ | ✅ | ✅ | ✅ | ✅ | ❌ |
| [Fonbnk](../core/crates/fiat/src/providers/fonbnk/provider.rs) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ❌ |

Payment methods include cards, Apple Pay, and Google Pay. Flashnet supports Cash App in the US only. Fonbnk supports mobile money and bank transfer in local currency, mostly across Africa. Availability varies by provider and country.

<sub>Reviewed 2026-09-02. Sources: [active provider factory](../core/crates/fiat/src/lib.rs), [provider contract](../core/crates/fiat/src/provider.rs), and [Paybis payment methods](../core/crates/fiat/src/providers/paybis/mapper.rs).</sub>

## NFT providers

NFT support includes wallet assets, collections, and individual asset details. Alchemy filters assets classified as spam, and Blockscout filters tokens whose reputation is not `ok`. Providers for the same chain are tried in order; Blockscout leaves NFTs with inline `data:` images to Alchemy, which hosts a copy.

| Provider | Active | Chains | Wallet assets | Collections | Asset details |
| --- | :---: | --- | :---: | :---: | :---: |
| [OpenSea](../core/crates/nft/src/providers/opensea/provider.rs) | ✅ | Ethereum, Polygon | ✅ | ✅ | ✅ |
| [Magic Eden Solana](../core/crates/nft/src/providers/magiceden/solana/provider.rs) | ✅ | Solana | ✅ | ✅ | ✅ |
| [Blockscout](../core/crates/nft/src/providers/blockscout/provider.rs) | ✅ | Arc | ✅ | ✅ | ✅ |
| [Alchemy NFT](../core/crates/nft/src/providers/alchemy/provider.rs) | ✅ | BNB Chain, Arc | ✅ | ✅ | ✅ |
| [TON](../core/crates/nft/src/providers/ton/provider.rs) | ✅ | TON | ✅ | ✅ | ✅ |

<sub>Reviewed 2026-09-27. Sources: [active provider factory](../core/crates/nft/src/factory.rs), [provider contract and fallback behavior](../core/crates/nft/src/provider.rs), [supported NFT chains](../core/crates/nft/src/chain_nft.rs), and [NFT settings](../core/crates/settings/src/lib.rs).</sub>

## Coverage gaps

This backlog only includes gaps that apply to an existing Gem chain, an active provider, or a current cross-platform inconsistency. Non-applicable and speculative capabilities—such as Bitcoin simulation or Bitcoin NFTs—and provider chains that Gem does not support are intentionally excluded.

| Area | Work | Applicable scope | References | Status |
| --- | --- | --- | --- | :---: |
| WalletConnect | Align advertised and supported EVM capabilities | EVM chains | <sub>[Core handler](../core/crates/gem_wallet_connect/src/request_handler/ethereum.rs) · [session method list](../core/gemstone/src/services/wallet_connect/rules.rs) · [EVM method reference](https://docs.walletconnect.network/wallet-sdk/chain-support/evm) · [approval](../core/gemstone/src/services/wallet_connect/client/mod.rs)</sub> | 🏗️ |
| WalletConnect | Add Bitcoin support | Bitcoin | <sub>[Core dispatcher](../core/crates/gem_wallet_connect/src/request_handler/mod.rs) · [WalletConnect Bitcoin spec](https://docs.walletconnect.network/wallet-sdk/chain-support/bitcoin)</sub> | 🏗️ |
| Uniswap v3 | Add provider coverage | Tempo | <sub>[Core deployment](../core/crates/gem_evm/src/uniswap/deployment/v3.rs) · [current deployments](https://developers.uniswap.org/docs/protocols/v3/deployments)</sub> | 🏗️ |
| Oku | Expand provider coverage | Ethereum, Optimism, Arbitrum, Polygon, ZKsync, Base, BNB Chain, Avalanche C-Chain, Blast, Linea, Celo, Manta, Unichain, World Chain, Monad | <sub>[Core deployment](../core/crates/gem_evm/src/uniswap/deployment/v3.rs) · [provider deployments](https://docs.oku.trade/home/extra-information/deployed-contracts)</sub> | 🏗️ |
| OKX DEX | Add Sui support | Sui | <sub>[Core provider](../core/crates/swapper/src/okx/provider.rs) · [Sui guide](https://web3.okx.com/onchainos/dev-docs-v5/dex-api/dex-use-swap-sui-quick-start)</sub> | 🏗️ |
| OKX DEX | Add TON support | TON | <sub>[Core provider](../core/crates/swapper/src/okx/provider.rs) · [TON guide](https://web3.okx.com/onchainos/dev-docs-v5/dex-api/dex-use-swap-ton-quick-start)</sub> | 🏗️ |
| Relay | Expand chain support | XRP Ledger, HyperCore | <sub>[Core transaction model](../core/crates/swapper/src/relay/model/mod.rs) · [live chains API](https://api.relay.link/chains)</sub> | 🏗️ |
| Across | Expand chain support | Solana, HyperCore, Tempo | <sub>[Core provider](../core/crates/swapper/src/across/provider.rs) · [live chains API](https://app.across.to/api/swap/chains)</sub> | 🏗️ |
| Chainflip | Support swaps from Bitcoin; currently destination-only | Bitcoin | <sub>[source-chain guard](../core/crates/swapper/src/chainflip/provider.rs) · [Core asset mapping](../core/crates/swapper/src/chainflip/client/model.rs) · [provider chains](https://docs.chainflip.io/protocol/supported-chains-assets/chains-assets)</sub> | 🏗️ |
| NEAR Intents | Support HyperCore destinations with explicit perps balance handling | HyperCore | <sub>[Core mapping](../core/crates/swapper/src/near_intents/assets.rs) · [HyperCore payouts](https://docs.near-intents.org/integration/distribution-channels/1click-api/hyperliquid)</sub> | 🏗️ |
| Bridgers | Expand chain support | Ethereum, Solana, Bitcoin, Litecoin and Dogecoin as source, Unichain, ZKsync, Tron | <sub>[Core mapping](../core/crates/swapper/src/bridgers/asset.rs) · [live token API](https://api.bridgers.xyz/api/exchangeRecord/getToken)</sub> | 🏗️ |
| Transactions | Record native coin paid by a contract's internal calls | Ethereum, Base | <sub>[Core mapper](../core/crates/gem_evm/src/rpc/mapper.rs) · [Multi-transfer transactions](#multi-transfer-transactions)</sub> | 🏗️ |
