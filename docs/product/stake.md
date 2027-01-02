# Stake

Earn rewards on a network's coin by delegating it to a validator (on TRON, by freezing it), see every delegation's state, and unstake, redelegate, withdraw or claim from one place.

```mermaid
flowchart LR
    A[Stake] --> B[Amount and validator] --> C[Confirm] --> D[Pending or Activating] --> E[Active]
    E --> F[Claim Rewards] --> C
    E --> G[Redelegate] --> C
    E --> H[Unstake] --> C --> I[Deactivating] --> J[Awaiting Withdrawal] --> K[Withdraw] --> C
```

1. The user opens a stakeable coin and taps its Staked row or the "Start staking" banner; the Stake screen shows the APR, the Lock Time and the Minimum amount.
2. Stake opens the Amount screen with the available balance, a Max that keeps a little back for future fees, and a recommended validator already picked; the Validators list shows Recommended first, then Active validators by APR.
3. Continue opens the confirmation screen with the amount, the validator, the network and the fee.
4. Each delegation shows its validator, its state (Active, Pending, Activating, Deactivating, Inactive, Awaiting Withdrawal), and its amount and value; delegations are listed largest first.
5. Tapping a delegation opens its details, which offer only the actions its state and network allow: Unstake (part or all), Redelegate, Withdraw and Claim Rewards.

## Expected results

| When | Expected | Why |
|---|---|---|
| An Active delegation has rewards | Rewards shows on it | |
| A delegation on an inactive or jailed validator has rewards | Rewards shows on it, and its details offer Claim Rewards | the rewards it earned stay claimable, and Claim Rewards on the Stake screen already takes them |
| A delegation has yet to activate or become available | a countdown says when | |
| The unstake wait moves with a queue (Ethereum) | the Stake screen shows Lock Time 5 days from the chain config, and its info sheet links to the docs page that explains the wait is an estimate | an ETH unstake waits in the validator exit queue (about a day in 2026) and then for its turn in the withdrawal sweep (up to 8 days, 4 on average); over the last year the typical wait was 5 days, and the fixed 3 days held in a quarter of cases |
| The unstake wait ends with the epoch (Solana) | the Stake screen shows Lock Time 1 day from the chain config | a Solana unstake becomes withdrawable when the current epoch ends; an epoch took about 26 hours in December 2026, down from 2–3 days when slots were slower |
| A delegation is Activating | its Status row opens a sheet saying the stake was received and becomes Active without any action, with a link to the staking guide | four support tickets asked why an ETH stake was still Activating; the wait is the staking provider's and the network's and cannot be predicted from the app, so the sheet names no duration and tells the user nothing is wrong |
| An ETH stake has rewards | its amount includes them, Rewards shows the part earned, and Unstake Max takes both | Everstake restakes the rewards into the stake, so they leave only with an unstake |
| A HYPE stake is less than 1 day old | it shows as Active, and Unstake opens a sheet saying how long until it can be unstaked | Hyperliquid locks HYPE for 1 day after each stake, while it keeps earning |
| The user taps a delegation awaiting withdrawal, in a wallet that can sign | straight to Withdraw | |
| The user delegates to a validator Gem does not recommend | the delegation shows the state the network reports for that validator | |
| No other active validator exists | no Redelegate | |
| A BNB Smart Chain delegation holds less than 1 BNB, as a partial unstake can leave it | no Redelegate | the network redelegates at least 1 BNB |
| The user redelegates | never to the validator being left | |
| The delegation is awaiting withdrawal | Withdraw is offered | |
| Several unstakes are ready to withdraw from one BNB Smart Chain validator, or several TRX unfreezes on TRON | one delegation awaiting withdrawal shows their total, and Withdraw shows that total | the network withdraws all of them at once |
| The user claims rewards on a network that claims one validator at a time and picks another validator | the amount becomes that validator's rewards | the claim takes every reward of the validator it names, so the amount is never typed |
| The coin is TRX on TRON | the user freezes and unfreezes it, and sees Energy and Bandwidth as "available / total" | |
| A TRON wallet has unclaimed rewards, with or without votes | Claim Rewards on the Stake screen shows the full amount and claims it; votes show no Rewards of their own | TRON keeps one reward total for the account, not one per vote, and it stays claimable after every TRX is unstaked |
| A TRON wallet claimed rewards less than 24 hours ago | Claim Rewards still shows the new rewards, and tapping it opens a sheet saying how long until they can be claimed | TRON allows one claim every 24 hours, while new rewards arrive every few hours |
| The user votes TRX on TRON, with Max or the whole frozen amount | Confirm shows every frozen TRX the vote names, and the Network Fee must be covered by the liquid TRX | a vote only assigns frozen TRX, while its fee burns liquid TRX, so the signed votes match the amount shown |
| Unclaimed rewards reach 1% of the active stake on a network where rewards are claimed (Cosmos, Osmosis, Injective, Sei, Celestia, TRON, Monad), for an address with a staking transaction in the last year | a Staking Rewards push, "{value} rewards available on {chain}", at most once every 30 days per address | on Ethereum, Sui and the other networks the rewards stay in the stake and leave only with an unstake, so a push would name rewards the user cannot claim |
| Several addresses or wallets on one device have rewards to claim | one Staking Rewards push per device every 7 days, even when several of its wallets hold the address; the others wait for a later day | a device staking on several networks would otherwise get several pushes the same day, and again together every month while the rewards stay unclaimed |
| The wallet has no delegations | a loading row until the first sync answers, then the empty state or the sync's error | the screen never says nothing is staked before it knows |

## Rules

- Earn (deposit with the best provider) sits behind the same screens but is behind a flag and not offered in the shipped apps.

Regional feature restrictions follow the shared [Feature availability](../PRODUCT.md#feature-availability) table. Unstake, Withdraw and Claim Rewards remain available.
