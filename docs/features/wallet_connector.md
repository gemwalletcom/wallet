# WalletConnect

Symbols are explained in [Core Features and Providers](../FEATURES.md#symbols).

A chain is supported when Core configuration returns it and the Core request dispatcher accepts its methods. Method-set links open the chain-specific handler. A chain with no method set here has none published by WalletConnect, so it is `➖` in the [chain table](../FEATURES.md#chains), not an implementation TODO. Bitcoin is `🏗️` because WalletConnect does publish a `bip122` method set and Core does not implement it.

| Method set | Namespace | Chains | Core-supported methods | Published methods missing in Core | WalletConnect reference |
| --- | --- | --- | --- | --- | --- |
| Bitcoin | `bip122` | Bitcoin 🏗️ | None | `getAccountAddresses`<br>`signMessage`<br>`signPsbt`<br>`sendTransfer` | <sub>[spec](https://docs.walletconnect.network/wallet-sdk/chain-support/bitcoin)</sub> |
| [EVM](../../core/crates/gem_wallet_connect/src/request_handler/ethereum.rs) | `eip155` | Every EVM chain | `eth_chainId`<br>`personal_sign`<br>`eth_signTypedData`<br>`eth_signTypedData_v4`<br>`eth_signTransaction`<br>`eth_sendTransaction`<br>`wallet_addEthereumChain`<br>`wallet_switchEthereumChain` | `eth_sign`<br>`eth_sendRawTransaction` | <sub>[spec](https://docs.walletconnect.network/wallet-sdk/chain-support/evm)</sub> |
| [Solana](../../core/crates/gem_wallet_connect/src/request_handler/solana.rs) | `solana` | Solana | `solana_signMessage`<br>`solana_signTransaction`<br>`solana_signAndSendTransaction`<br>`solana_signAllTransactions` | `solana_getAccounts`<br>`solana_requestAccounts` | <sub>[spec](https://docs.walletconnect.network/wallet-sdk/chain-support/solana)</sub> |
| [Sui](../../core/crates/gem_wallet_connect/src/request_handler/sui.rs) | `sui` | Sui | `sui_getAccounts`<br>`sui_signPersonalMessage`<br>`sui_signTransaction`<br>`sui_signAndExecuteTransaction` | ➖ | <sub>[spec](https://docs.walletconnect.network/wallet-sdk/chain-support/sui)</sub> |
| [TON](../../core/crates/gem_wallet_connect/src/request_handler/ton.rs) | `ton` | TON | `ton_sendMessage`<br>`ton_signData` | ➖ | <sub>[spec](https://docs.walletconnect.network/wallet-sdk/chain-support/ton)</sub> |
| [Tron](../../core/crates/gem_wallet_connect/src/request_handler/tron.rs) | `tron` | Tron | `tron_signMessage`<br>`tron_signTransaction`<br>`tron_sendTransaction` | `tron_getBalance` (optional) | <sub>[spec](https://docs.walletconnect.network/wallet-sdk/chain-support/tron)</sub> |

Core's session-wide method list, consumed by both platform approval paths and by the one-click-auth namespace, advertises only the methods the request handler accepts. A method the handler cannot serve is absent from the method enum, so an incoming request for it reads as unsupported. `solana_signAllTransactions` signs each transaction of the batch after its own review and answers with every signed transaction in the order received.

To do: align advertised and supported EVM capabilities, from the [Core handler](../../core/crates/gem_wallet_connect/src/request_handler/ethereum.rs), the [session method list](../../core/gemstone/src/services/wallet_connect/rules.rs) and [approval](../../core/gemstone/src/services/wallet_connect/client/mod.rs) against the [EVM method reference](https://docs.walletconnect.network/wallet-sdk/chain-support/evm).

<sub>Reviewed 2026-09-02. Sources: [advertised chains](../../core/gemstone/src/config/wallet_connect.rs), [session method list](../../core/gemstone/src/services/wallet_connect/rules.rs), [method identifiers](../../core/crates/primitives/src/wallet_connector.rs), [Core dispatcher](../../core/crates/gem_wallet_connect/src/request_handler/mod.rs), [approval](../../core/gemstone/src/services/wallet_connect/client/mod.rs).</sub>
