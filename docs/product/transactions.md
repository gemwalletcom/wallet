# Transactions

The Activity tab: everything the wallet sent, received, swapped or staked, grouped by day, with every pending transaction tracked until the network settles it.

```mermaid
flowchart LR
    A[Transaction sent] --> B[Pending] --> C{Network result}
    C --> D[Successful]
    C --> E[Failed or Reverted]
    B --> F[Push notification] --> G[Transaction details]
```

1. Activity lists transactions newest first under Today, Yesterday or the date, each with its type (Sent, Received, Swap, Stake and so on), the asset, the amount and its value, and a Pending badge while it is unconfirmed; filters narrow by type and network.
2. A pending transaction is tracked in the background, even after the app is closed, and its status and the balances update when the network confirms it.
3. Tapping a row opens Transaction details: the header with the amount and value, Date, Status, Recipient or Sender, Network Fee, a transfer's memo when there is one, and "View on" the explorer; a swap shows its progress and offers Swap Again.
4. A push about a transaction opens its details.

```mermaid
flowchart LR
    A[Activity] --> B[Filter by type or network] --> C[Row] --> D[Transaction details] --> E[View on explorer]
    D --> F[Swap Again]
```

## Expected results

| When | Expected | Why |
|---|---|---|
| A transaction is sent | a Pending row at once, tracked until the network settles it, whatever screen the user is on | |
| The network settles it | Successful, or Failed or Reverted | amounts and status come from the network, never from the app's guess |
| A swap | listed under both the asset paid and the asset received | the user looks for it under either |
| A refunded swap | keeps the pair the user asked for and shows what came back below it, in the asset and on the network it came back in; it is also listed under that asset, which turns on and refreshes its balance | the refund can arrive in another asset, and funds the wallet does not show look lost |
| A refund whose asset or amount is unknown | shows Refunded without an amount | a guessed amount is worse than none |
| A swap, a stake or any other transaction that is not a transfer carries a memo, such as a THORChain swap instruction | its details show no memo | the memo there is the provider's or the network's instruction, not a note the user wrote or needs |
| A swap paid Gem's fee from the amount paid, such as `0.01 ETH` with a `0.00005 ETH` fee | it shows `0.01 ETH` paid, on every network and provider | it matches the amount the user swapped |
| Any transaction fails on the network | a Failed transaction of the same type, asset, amount and recipient as its request, listed only by the wallet that sent it; a failed swap shows the least it would have accepted; which networks keep which types is declared in [Transaction history](../features/transactions.md#transaction-history) | nothing moved, so the request is all the network keeps, and nothing reached the recipient |
| A token without a price claims that the wallet sent it, in a transaction the wallet did not sign | no row and no push | anyone can create such a token to put a lookalike of a real recipient in the history, hoping the user copies it |
| The user taps a swap's header or Swap Again | Swap opens only where the asset screen offers it: nothing in a watch-only wallet or for an asset that cannot be swapped | the details follow the same rule as a link |
| The user taps a perpetual's header | the market opens only where the wallet screen shows Perpetuals | |
| The wallet switches while details are open, such as a push for another wallet | the details stay on the wallet they were opened for | an open details screen never blanks or swaps |
| A transaction is deleted while its details are open | the details keep showing it | an open details screen never blanks or swaps |
| A transaction push is tapped | its details open at once; until the wallet has the transaction, a loader shows while it comes from Gem's server | the wallet shows only what its history or Gem's server holds, never what a push carries |
| The transaction cannot be loaded | an error with Try Again in place of the details | the user can retry without going back |
| The user taps an address | its page, with the name the user already sees for it: a contact or own wallet name first, a contact's picture or initials as on Confirm, a token's or validator's logo | the address is recognisable |
| The address page opens | the full address, copied with a tap, the type and the balances | |
| The address is flagged | "Suspicious address" under its picture, the same warning as on Confirm, even for a contact | |
| The address is a contract, token or validator | no balances | they are not fetched for anything but a plain address |
| The wallet has no transactions | "Your activity will appear here. Make your first transaction" | |
| A refresh fails | the transactions already stored stay; with none, the error takes the list's place | a failed refresh never blanks the list |
| The user scrolls Activity, an asset's transactions or a market's activity | the newest 50 show at once and the next 50 join the end before the user reaches it, up to 1,000, with no spinner | only stored transactions are listed; scrolling never asks Gem's server |

The fee follows the shared [Network Fee](../PRODUCT.md#network-fee) section.

## Transactions from before an import

An imported wallet already has a past on its networks. Activity opens with what Gem's server knows and fills in while the server looks up the rest.

```mermaid
sequenceDiagram
    participant App
    participant Gem as Gem's server
    participant Network as Each network
    App->>Gem: Wallet imported
    App->>Gem: Load transactions
    Gem-->>App: The transactions it already has
    Gem->>Network: Look up each address
    Network-->>Gem: Past transactions
    Gem-->>App: New transactions found
    App->>Gem: Load transactions
    App->>Network: Refresh the balances they moved
```

1. The user imports a wallet, and Activity shows the transactions Gem's server already has.
2. Gem's server looks up the past transactions of every address in the wallet, on all its networks at the same time.
3. Activity fills in as they are found, without the user refreshing: the first ones at once, the rest in groups.

| When | Expected | Why |
|---|---|---|
| Past transactions are found | they are listed under their own dates, with no push | they are not news |
| Many are found one after another | they arrive in groups, not one by one | each arrival refreshes the list and the balances |
| Another wallet in the app has the same address | they appear in both wallets | it is the same account on the network |
| The address has a long past | only its newest transactions are looked up, up to a limit for each network | |
| The network offers no lookup by address, such as opBNB or Mantle | Activity starts with the transactions made after the import | |
| The wallet was created in the app | nothing is looked up | a created wallet has no history |

## Transactions with several transfers

One transaction can move funds to several addresses, such as an exchange payout or a batch send.

| Network | Activity shows |
|---|---|
| Ethereum and other EVM networks, for tokens | each wallet sees only its own transfer, also when another address submitted the transaction, such as a smart account's bundler or a relayer; a wallet that sends one token and receives another in a contract call, such as a swap that a solver settles (CoW Swap, UniswapX, 1inch Fusion), sees a swap of the two, with no provider named; transfers of zero are left out when the wallet has others; a batch of more than 100 transfers shows only to the wallet that sent it |
| Bitcoin, Bitcoin Cash, Litecoin, Dogecoin, Dash and Zcash | each wallet sees what it sent or received |
| Cardano | each wallet sees the ADA it sent or received; other tokens in the same transaction are not shown |
| Zcash, when value moves between a transparent address and a shielded pool | the shielded amount is read from the transaction and counted as sent or received; the fee excludes it, and the shielded counterparty shows no address because the chain hides it |
| Every other network | not supported yet: Activity shows one of the transfers, or none |

## Push notifications

A settled transaction pushes to every device subscribed to the wallet. A failed one pushes only to the sender, naming the action with the same word as the successful push; a failed incoming transaction pushes nothing, because nothing arrived.

| Type | Successful | Failed or Reverted |
|---|---|---|
| Transfer, sent | 💸 Sent: 1 SOL<br>To 7YjV…RACA | ❌ Transfer: Failed<br>To 7YjV…RACA |
| Transfer, received | 💰 Received: 1 SOL<br>From 7YjV…RACA | no push |
| NFT, sent | 🖼️ Sent NFT: #1234…<br>To 7YjV…RACA | ❌ Transfer: Failed<br>To 7YjV…RACA |
| NFT, received | 🖼️ Received NFT: #1234…<br>From 7YjV…RACA | no push |
| Swap | 🔄 Swap from USDC to SOL<br>1 USDC > 0.0084 SOL | ❌ Swap: Failed |
| Swap, refunded | ↩️ Swap: Refunded<br>1.12 USDC; no second line when the returned amount is unknown | |
| Token approval | ✅ Token Approval USDC<br>To Uniswap | ❌ Token Approval: Failed |
| Stake | 🔒 Stake 10 SOL<br>To Everstake | ❌ Stake: Failed |
| Unstake | 🔒 Unstake 10 SOL<br>From Everstake | ❌ Unstake: Failed |
| Redelegate | 🔄 Redelegate 10 SOL<br>To Everstake | ❌ Redelegate: Failed |
| Claim rewards | 🎁 Claim Rewards 0.1 SOL | ❌ Claim Rewards: Failed |
| Withdraw, stake or earn | 🔓 Withdraw 10 SOL<br>From Everstake | ❌ Withdraw: Failed |
| Earn deposit | 🔒 Stake 10 USDC<br>To Yo | ❌ Stake: Failed |
| Freeze, Unfreeze | Freeze 10 TRX, Unfreeze 10 TRX | ❌ Freeze: Failed, ❌ Unfreeze: Failed |
| Contract call | 💸 Sent: 0.5 SOL<br>To JUP6…TaV4 | ❌ Smart Contract: Failed |
| Perpetual open, close | 📈 Long BTC<br>Entered at $65,000 🚀; 📉 Short BTC<br>You made $12 💰 | no push; only filled Hyperliquid orders are recorded |
| Asset activation, perpetual modify | no push | no push |

The second line is the push body; a failed swap, approval, stake action or contract call has none. A failed transfer says Transfer rather than Sent, because nothing was sent.
