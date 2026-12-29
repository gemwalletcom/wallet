# Portfolio

Symbols are explained in [Core Features and Providers](../FEATURES.md#symbols).

## Balance history

Where the [Portfolio](../product/portfolio.md) gets a coin's past from. A network is supported only when its balance changes add up exactly to the real balance, fees included; until then its coins show Not Available. The table is in the order networks are added: the most used ones whose history is easy to read come first.

| Chains | Status | Source | Adds up to the balance | To do | Client |
| --- | :---: | --- | --- | --- | --- |
| Bitcoin, Bitcoin Cash, Litecoin, Dogecoin, Dash, Zcash | ✅ | The node's own balance history | Yes | ➖ | [Bitcoin](../../core/crates/gem_bitcoin/src/provider/balances.rs) |
| Tron | ✅ | TronGrid transactions, TRC-20 transfers and payments made by contracts | Yes, TRX and TRC-20 | ➖ | [TronGrid](../../core/crates/gem_tron/src/rpc/trongrid/client.rs) |
| Ethereum, Base, Arbitrum, Polygon, Optimism, Gnosis, Celo, World Chain, Berachain, Ink, Unichain, Robinhood Chain, Arc | 🏗️ | Blockscout native balance history and token transfers | Not checked | Check it on each network, then map both | [Blockscout](../../core/crates/gem_evm/src/rpc/blockscout.rs) |
| TON | 🏗️ | Toncenter balance before and after each transaction, and jetton transfers | Yes, TON; jettons except those created without a transfer | Map both to balance changes | [Toncenter](../../core/crates/gem_ton/src/rpc/client.rs) |
| XRP Ledger | 🏗️ | Balances before and after each transaction | Yes, XRP; tokens not checked | Check tokens, then map both | [XRP](../../core/crates/gem_xrp/src/rpc/client.rs) |
| Sui | 🏗️ | Balance changes of each transaction | Yes, SUI; one of six tokens did not | Find the missing token change, then map them | [Sui GraphQL](../../core/crates/gem_sui/src/rpc/indexer/mod.rs) |
| Solana | 🏗️ | Balances before and after each transaction | Yes, SOL in recent transactions; tokens not checked | Needs a read per transaction and per token account, so a provider that returns them together | [Solana](../../core/crates/gem_solana/src/rpc/client.rs) |
| Algorand | 🏗️ | Algorand Indexer transactions | Yes, ALGO; tokens not checked | Check tokens, then map both | [Algorand Indexer](../../core/crates/gem_algorand/src/rpc/indexer/mod.rs) |
| BNB Chain | ❌ | None complete | No, BNB moved by contracts is missing | Needs a provider that reports it | [Ankr](../../core/crates/gem_evm/src/rpc/ankr.rs) |
| Stellar | ❌ | None complete | No, the public server keeps about a year | Needs a server with the full history | [Stellar](../../core/crates/gem_stellar/src/rpc/client.rs) |
| Other chains | ❌ | Not reviewed | Not checked | Review the source | ➖ |

<sub>Reviewed 2026-12-29 with the public test addresses of each network's tests. Sources: [history source per chain](../../core/crates/primitives/src/chain.rs), [balance history contract](../../core/crates/chain_traits/src/lib.rs), [Blockscout balance history](https://docs.blockscout.com/api-reference/addresses/get-native-coin-balance-history-for-an-address-showing-all-balance-changes).</sub>
