# Portfolio

What the wallet was worth over time and what it earned, from the balance it really held at each moment.

```mermaid
flowchart LR
    A[Networks that report balance history] --> C[Balance changes of each address]
    B[Every other network: the transactions Gem recorded] --> C
    C --> D[Balance at each point of the chart]
    E[Balance now] --> D
    D --> F[Value at each point = balance then × price then]
```

```mermaid
flowchart LR
    A[The user opens the Portfolio] --> B{History older than an hour?}
    B -->|No| C[The chart uses the history Gem has]
    B -->|Yes| C
    B -->|Yes| D[The balance changes of this wallet are read again]
    D --> E[The next refresh of the chart shows them]
```

1. The user taps the 24h change under the wallet's total and the Portfolio opens.
2. The chart shows what the wallet held at each moment, at the price of that moment.
3. Value and PnL in the top corner switch the chart between what the wallet was worth and what it earned over the period.
4. Picking another period redraws the chart for it, and All Time High and All Time Low come from the values on it.

The Perpetuals view of the Portfolio follows [Perpetuals](perpetuals.md), and both charts follow the shared [Charts](../PRODUCT.md#charts) section.

## Expected results

| When | Expected | Why |
|---|---|---|
| The user received an asset in March | the chart before March does not count it | the chart is the wallet's own history, not today's balance at old prices |
| The user sold or sent all of an asset | its past value stays in the chart | |
| The asset is hidden | it is left out of the chart, as it is left out of the total | the last point and the total agree |
| The wallet held nothing yet at the start of the period | the chart starts at the first balance | a flat zero line hides the real movement |
| The user adds or takes out funds | the value moves with them, PnL does not | Value is what the wallet was worth, PnL is what the prices earned it |
| The price of a held asset moves | PnL moves by the balance held then × the price change; it starts at zero with the period | |
| Nothing moves over the period, as with only stablecoins or no perpetual trades | the chart is a flat line and the change is zero, for wallets and Perpetuals | zero is a real result; Not Available means the data is missing |
| The user swaps one asset for another | PnL keeps what the sold asset earned and goes on with the received one; the swap's price difference and the network fees are not part of PnL | |
| The Portfolio opens, or the user switches between Portfolio and Perpetuals | the wallet opens on Value, Perpetuals on PnL | |
| Funds are staked or unstaked | only the network fee changes the balance | staked funds still belong to the wallet |
| A swap pays out on another network | the paid asset leaves and the received asset arrives at the time of the swap | |
| A transaction is pending | it changes the chart once it completes | |
| The Portfolio opens before the wallet's history, or its latest transaction, was collected | the chart opens at once from what Gem has, with today's balance counted for the missing part, so a new deposit looks held all along until the history is read again, at most once an hour | collecting the history never holds back the screen |
| An asset has no recorded changes, or its network refuses the history of a very busy address | its balance now counts for the whole period | |
| A recorded change is missing | the balance at a point never goes below zero | |
| Staking rewards build up without a transaction | earlier points count them as already held | no transaction says when they arrived |

## Platform differences

None recorded.

## Rules

- A wallet's history is collected only when its Portfolio opens; nothing goes through wallets in the background.
- A network has one source of balance changes, its own history or the transactions Gem recorded, never both, because the same transfer would count twice.
