# Transactions

Symbols are explained in [Core Features and Providers](../FEATURES.md#symbols).

## Indexing providers

The table lists backend address-history providers by chain. Chains marked unsupported have no address-history coverage.

| Gem chain | Providers |
| --- | --- |
| Bitcoin | [Node](../../core/crates/gem_bitcoin/src/rpc/client.rs) |
| Bitcoin Cash | [Node](../../core/crates/gem_bitcoin/src/rpc/client.rs) |
| Litecoin | [Node](../../core/crates/gem_bitcoin/src/rpc/client.rs) |
| Ethereum | [Etherscan](../../core/crates/gem_evm/src/rpc/etherscan.rs), [Ankr](../../core/crates/gem_evm/src/rpc/ankr.rs), [Blockscout](../../core/crates/gem_evm/src/rpc/blockscout.rs) |
| BNB Chain | [Ankr](../../core/crates/gem_evm/src/rpc/ankr.rs) |
| Solana | [Node](../../core/crates/gem_solana/src/rpc/client.rs) |
| Polygon | [Etherscan](../../core/crates/gem_evm/src/rpc/etherscan.rs), [Ankr](../../core/crates/gem_evm/src/rpc/ankr.rs), [Blockscout](../../core/crates/gem_evm/src/rpc/blockscout.rs) |
| THORChain | [Node](../../core/crates/gem_cosmos/src/rpc/client.rs) |
| MayaChain | [Node](../../core/crates/gem_cosmos/src/rpc/client.rs) |
| Cosmos | [Node](../../core/crates/gem_cosmos/src/rpc/client.rs) |
| Osmosis | [Node](../../core/crates/gem_cosmos/src/rpc/client.rs) |
| Arbitrum | [Etherscan](../../core/crates/gem_evm/src/rpc/etherscan.rs), [Ankr](../../core/crates/gem_evm/src/rpc/ankr.rs), [Blockscout](../../core/crates/gem_evm/src/rpc/blockscout.rs) |
| TON | [Node](../../core/crates/gem_ton/src/rpc/client.rs) |
| Tron | [TronGrid](../../core/crates/gem_tron/src/rpc/trongrid/client.rs) |
| Dogecoin | [Node](../../core/crates/gem_bitcoin/src/rpc/client.rs) |
| Dash | [Node](../../core/crates/gem_bitcoin/src/rpc/client.rs) |
| Zcash | [Node](../../core/crates/gem_bitcoin/src/rpc/client.rs) |
| Optimism | [Ankr](../../core/crates/gem_evm/src/rpc/ankr.rs), [Blockscout](../../core/crates/gem_evm/src/rpc/blockscout.rs) |
| Aptos | [Node](../../core/crates/gem_aptos/src/rpc/client.rs) |
| Base | [Ankr](../../core/crates/gem_evm/src/rpc/ankr.rs), [Blockscout](../../core/crates/gem_evm/src/rpc/blockscout.rs) |
| Avalanche C-Chain | [Ankr](../../core/crates/gem_evm/src/rpc/ankr.rs) |
| Sui | [Sui GraphQL](../../core/crates/gem_sui/src/rpc/indexer/mod.rs) |
| XRP Ledger | [Node](../../core/crates/gem_xrp/src/rpc/client.rs) |
| opBNB | Unsupported |
| Fantom | [Ankr](../../core/crates/gem_evm/src/rpc/ankr.rs) |
| Gnosis | [Ankr](../../core/crates/gem_evm/src/rpc/ankr.rs), [Blockscout](../../core/crates/gem_evm/src/rpc/blockscout.rs) |
| Celestia | [Node](../../core/crates/gem_cosmos/src/rpc/client.rs) |
| Injective | [Node](../../core/crates/gem_cosmos/src/rpc/client.rs) |
| Sei | [Node](../../core/crates/gem_cosmos/src/rpc/client.rs) |
| Sei EVM | Unsupported |
| Manta | Unsupported |
| Noble | [Node](../../core/crates/gem_cosmos/src/rpc/client.rs) |
| ZKsync | [ZKsync Explorer](../../core/crates/gem_evm/src/rpc/etherscan.rs), [Alchemy](../../core/crates/gem_evm/src/rpc/alchemy.rs) |
| Linea | [Ankr](../../core/crates/gem_evm/src/rpc/ankr.rs) |
| Mantle | Unsupported |
| Celo | [Etherscan](../../core/crates/gem_evm/src/rpc/etherscan.rs), [Blockscout](../../core/crates/gem_evm/src/rpc/blockscout.rs), [Alchemy](../../core/crates/gem_evm/src/rpc/alchemy.rs) |
| NEAR | [FastNear](../../core/crates/gem_near/src/rpc/indexer/mod.rs) |
| World Chain | [Etherscan](../../core/crates/gem_evm/src/rpc/etherscan.rs), [Blockscout](../../core/crates/gem_evm/src/rpc/blockscout.rs), [Alchemy](../../core/crates/gem_evm/src/rpc/alchemy.rs) |
| Stellar | [Node](../../core/crates/gem_stellar/src/rpc/client.rs) |
| Sonic | Unsupported |
| Algorand | [Algorand Indexer](../../core/crates/gem_algorand/src/rpc/indexer/mod.rs) |
| Polkadot | [Subscan](../../core/crates/gem_polkadot/src/rpc/indexer/mod.rs) |
| Plasma | Unsupported |
| Cardano | [Node](../../core/crates/gem_cardano/src/rpc/client.rs) |
| Berachain | [Etherscan](../../core/crates/gem_evm/src/rpc/etherscan.rs), [Blockscout](../../core/crates/gem_evm/src/rpc/blockscout.rs), [Alchemy](../../core/crates/gem_evm/src/rpc/alchemy.rs) |
| Ink | [Blockscout](../../core/crates/gem_evm/src/rpc/blockscout.rs), [Alchemy](../../core/crates/gem_evm/src/rpc/alchemy.rs) |
| Unichain | [Etherscan](../../core/crates/gem_evm/src/rpc/etherscan.rs), [Blockscout](../../core/crates/gem_evm/src/rpc/blockscout.rs), [Alchemy](../../core/crates/gem_evm/src/rpc/alchemy.rs) |
| Hyperliquid | [Etherscan](../../core/crates/gem_evm/src/rpc/etherscan.rs), [Alchemy](../../core/crates/gem_evm/src/rpc/alchemy.rs) |
| HyperCore | [Node](../../core/crates/gem_hypercore/src/provider/transactions.rs) |
| Monad | [Etherscan](../../core/crates/gem_evm/src/rpc/etherscan.rs), [Alchemy](../../core/crates/gem_evm/src/rpc/alchemy.rs) |
| X Layer | [Ankr](../../core/crates/gem_evm/src/rpc/ankr.rs) |
| Robinhood Chain | [Blockscout](../../core/crates/gem_evm/src/rpc/blockscout.rs), [Alchemy](../../core/crates/gem_evm/src/rpc/alchemy.rs) |
| Stable | Unsupported |
| Tempo | Unsupported |
| Arc | [Blockscout](../../core/crates/gem_evm/src/rpc/blockscout.rs), [Alchemy](../../core/crates/gem_evm/src/rpc/alchemy.rs) |

<sub>Reviewed 2026-09-17. External method references: [Blockscout PRO chains](https://docs.blockscout.com/devs/pro-api) · [Blockscout transactions](https://docs.blockscout.com/api-reference/get-address-transactions) · [Blockscout token transfers](https://docs.blockscout.com/api-reference/get-address-token-transfers) · [Blockscout token balances](https://docs.blockscout.com/api-reference/get-all-tokens-balances-for-the-address) · [Ankr Advanced API](https://www.ankr.com/docs/advanced-api/overview/) · [Etherscan transactions](https://docs.etherscan.io/api-reference/endpoint/txlist) · [Etherscan token transfers](https://docs.etherscan.io/api-reference/endpoint/tokentx) · [Etherscan chains](https://docs.etherscan.io/supported-chains) · [ZKsync Explorer API](https://docs.zksync.io/zksync-era/tooling/block-explorers) · [Alchemy Transfers API](https://www.alchemy.com/docs/reference/transfers-api-quickstart) · [Sui GraphQL](https://docs.sui.io/develop/accessing-data/graphql/graphql-rpc) · [TronGrid account transactions](https://developers.tron.network/reference/get-transaction-info-by-account-address) · [TronGrid TRC-20 transactions](https://developers.tron.network/reference/get-trc20-transaction-info-by-account-address) · [Algorand Indexer](https://dev.algorand.co/reference/rest-api/indexer/).</sub>

## Transaction history

What Core records from each chain's history, by transaction type, and what a failed transaction becomes. A failed transaction that keeps the request is recorded with the type, asset, amount and recipient the wallet sent, and only the sender lists it; a failed swap shows the least it would have accepted. Rows marked PR describe the open pull request named under the table.

| Chains | Transfer | Swap | Stake | Approval | NFT | Failed | Core mapping |
| --- | :---: | :---: | :---: | :---: | :---: | --- | --- |
| Bitcoin, Bitcoin Cash, Litecoin, Dogecoin, Dash, Zcash | ✅ | ❌ | ➖ | ➖ | ➖ | Never in a block | [Bitcoin](../../core/crates/gem_bitcoin/src/provider/transactions_mapper.rs) |
| Cardano | ✅ | ➖ | ➖ | ➖ | ➖ | Never in a block | [Cardano](../../core/crates/gem_cardano/src/provider/transactions_mapper.rs) |
| EVM chains | ✅ | ✅ | ❌ | ✅ | ✅ | Keeps the request; NFT transfers, Earn, BNB Chain and Monad staking, Aerodrome, Mayan and CoW swaps become a contract call | [EVM](../../core/crates/gem_evm/src/rpc/mapper.rs) |
| Ethereum | ✅ | ✅ | ✅ | ✅ | ✅ | Keeps the request, Everstake stake and unstake included | [EVM](../../core/crates/gem_evm/src/rpc/mapper.rs) |
| Solana | ✅ | ✅ | ✅ | ❌ | ✅ | Keeps the request (PR); exact-out and CPI-only swaps become a contract call | [Solana](../../core/crates/gem_solana/src/provider/transaction_mapper.rs) |
| Tron | ✅ | ❌ | ✅ | ✅ | ➖ | Keeps the request; swaps become a contract call | [Tron](../../core/crates/gem_tron/src/provider/transactions_mapper.rs) |
| TON | ✅ | ✅ | ➖ | ➖ | ✅ | Keeps the request (PR); NFT transfers dropped, multi-hop swaps become a contract call | [TON](../../core/crates/gem_ton/src/provider/transactions_mapper.rs) |
| Stellar | ✅ | ✅ | ➖ | ➖ | ➖ | Keeps the request | [Stellar](../../core/crates/gem_stellar/src/provider/transactions_mapper.rs) |
| XRP Ledger | ✅ | ✅ | ➖ | ➖ | ➖ | Keeps the request | [XRP](../../core/crates/gem_xrp/src/provider/transactions_mapper.rs) |
| NEAR | ✅ | ❌ | ➖ | ➖ | ➖ | Keeps the request | [NEAR](../../core/crates/gem_near/src/rpc/mapper/fungible_token.rs) |
| Polkadot | ✅ | ❌ | ➖ | ➖ | ➖ | Keeps the request; `transferAll` dropped | [Polkadot](../../core/crates/gem_polkadot/src/provider/transactions_mapper.rs) |
| Aptos | ✅ | ✅ | ✅ | ➖ | ➖ | Dropped | [Aptos](../../core/crates/gem_aptos/src/provider/transactions_mapper.rs) |
| Sui | ✅ | ✅ | ✅ | ➖ | ➖ | Dropped | [Sui](../../core/crates/gem_sui/src/provider/transactions_mapper.rs) |
| Cosmos chains | ✅ | ❌ | ✅ | ➖ | ➖ | Dropped | [Cosmos](../../core/crates/gem_cosmos/src/provider/transactions_mapper.rs) |
| Algorand | ✅ | ➖ | ➖ | ➖ | ➖ | Never in a block | [Algorand](../../core/crates/gem_algorand/src/provider/transactions_mapper.rs) |
| HyperCore | ❌ | ✅ | ❌ | ➖ | ➖ | Never in a block: only fills are indexed | [HyperCore](../../core/crates/gem_hypercore/src/provider/transactions_mapper.rs) |

<sub>Reviewed 2026-12-26. ❌ = the wallet supports the action on this chain, but history records it as a contract call or not at all. PR: Solana is [#2251](https://github.com/gemwalletcom/wallet/pull/2251), TON is [#2254](https://github.com/gemwalletcom/wallet/pull/2254); on main a failed Solana stake keeps zero value and a failed TON jetton transfer or swap is dropped.</sub>

## Multi-transfer transactions

One transaction can pay several recipients. Core keeps one record per hash with every transfer in `TransactionAssetTransfersMetadata`, each wallet sees only its own transfer, and storage keeps only the transfers to or from subscribed addresses. UTXO chains list their recipients as outputs instead. The exchange column lists the exchanges whose withdrawals were seen using that shape.

| Chains | Shape | Exchanges seen sending it | Status | Core mapping |
| --- | --- | --- | :---: | --- |
| Bitcoin | Outputs to several addresses | Binance, OKX, Bybit, KuCoin, Gate, Bitget, HTX | ✅ | [UTXO projection](../../core/crates/primitives/src/transaction.rs) |
| Litecoin | Outputs to several addresses | Binance, OKX, Bybit, KuCoin, Gate | ✅ | [UTXO projection](../../core/crates/primitives/src/transaction.rs) |
| Dogecoin | Outputs to several addresses | OKX, Gate, HTX, Bybit, occasionally | ✅ | [UTXO projection](../../core/crates/primitives/src/transaction.rs) |
| Bitcoin Cash, Dash, Zcash | Outputs to several addresses | Not sampled | ✅ | [UTXO projection](../../core/crates/primitives/src/transaction.rs) |
| Cardano | Outputs to several addresses | None seen | ✅ | [Cardano](../../core/crates/gem_cardano/src/provider/transactions_mapper.rs) |
| EVM chains | ERC-20 transfers from the sender, its payout contract or its smart account | Coinbase on Ethereum and Base; Binance on Ethereum, Base, Polygon and Arbitrum; MEXC on Ethereum. None seen on BNB Chain | ✅ | [EVM](../../core/crates/gem_evm/src/rpc/mapper.rs) |
| Ethereum, Base | Native coin paid by a contract's internal calls | Coinbase, for single withdrawals too | ❌ | [EVM](../../core/crates/gem_evm/src/rpc/mapper.rs) |
| Solana | Several System transfers, or several SPL token transfers | Binance (45% of its withdrawals), Bitget | ✅ | [Solana](../../core/crates/gem_solana/src/provider/transaction_mapper.rs) |
| Tron | A contract paying several TRC-20 transfers | None seen | ❌ | [Tron](../../core/crates/gem_tron/src/provider/transactions_mapper.rs) |
| TON | One wallet message per recipient, including highload wallets | Binance, Bybit, MEXC, Bitget | ✅ | [TON](../../core/crates/gem_ton/src/provider/transactions_mapper.rs) |
| Polkadot | `utility.batch`, `batchAll` or `forceBatch` of balance transfers | Binance and one unlabeled exchange | ✅ | [Polkadot](../../core/crates/gem_polkadot/src/provider/transactions_mapper.rs) |
| Aptos | `batch_transfer_fungible_assets` | Binance, for single withdrawals too | ✅ | [Aptos](../../core/crates/gem_aptos/src/provider/transactions_mapper.rs) |
| Sui | One programmable transaction paying several recipients | Binance, OKX, Bybit | ✅ | [Sui](../../core/crates/gem_sui/src/provider/transactions_mapper.rs) |
| NEAR | Several NEP-141 transfers | None seen | ✅ | [NEAR](../../core/crates/gem_near/src/rpc/mapper/fungible_token.rs) |
| Stellar | Several payment operations | None seen; payout apps and custodians use it | ✅ | [Stellar](../../core/crates/gem_stellar/src/provider/transactions_mapper.rs) |
| Cosmos chains | `MsgMultiSend`, or several `MsgSend` | None seen | ❌ | [Cosmos](../../core/crates/gem_cosmos/src/provider/transactions_mapper.rs) |
| XRP Ledger | Batch, where each inner payment has its own hash | None seen | ➖ | [XRP](../../core/crates/gem_xrp/src/provider/transactions_mapper.rs) |
| Algorand | Groups, where each member has its own id | None seen | ➖ | [Algorand](../../core/crates/gem_algorand/src/provider/transactions_mapper.rs) |

<sub>Reviewed 2026-11-28. Exchanges: the latest outgoing transactions of the publicly labeled hot wallets of Binance, Coinbase, OKX, Bybit, Kraken, Bitget, KuCoin, Gate, MEXC, HTX, Upbit and Crypto.com, sampled on each chain where a label exists. "None seen" means no sampled wallet sent that shape.</sub>
