# Portfolio

What the wallet was worth over time and what it earned, from the balance it really held at each moment. It counts Bitcoin and the coins built like it (Litecoin, Dogecoin, Bitcoin Cash, Dash, Zcash), whose networks report every change of an address; other coins join once their full history can be read.

```mermaid
flowchart LR
    A[The network's own history of an address] --> C[Balance changes of each address]
    C --> D[Balance at each past point]
    E[Balance now] --> G[Balance at the latest point]
    D --> F[Value at each point = balance then × price then]
    G --> F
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
| The wallet also holds coins whose full history cannot be read | they are left out of the value, the chart and PnL, so the Portfolio can be lower than the wallet's total | a made-up past is worse than a missing one |
| The wallet holds none of the supported coins | the chart shows Not Available | |
| The user received an asset in March | the chart before March does not count it | the chart is the wallet's own history, not today's balance at old prices |
| The user sold or sent all of an asset | its past value stays in the chart | |
| The asset is hidden | it is left out of the chart, as it is left out of the total | |
| The wallet held nothing yet at the start of the period | the chart starts at the first balance | a flat zero line hides the real movement |
| The user adds or takes out funds | the value moves with them, PnL does not | Value is what the wallet was worth, PnL is what the prices earned it |
| The price of a held asset moves | PnL moves by the balance held then × the price change; it starts at zero with the period | |
| Nothing moves over the period, as with no perpetual trades | the chart is a flat line and the change is zero, for wallets and Perpetuals | zero is a real result; Not Available means the data is missing |
| The user swaps an asset | it leaves or arrives like any other transfer; PnL keeps what a sold asset earned, and the network fee is not part of PnL | |
| The Portfolio opens, or the user switches between Portfolio and Perpetuals | the wallet opens on Value, Perpetuals on PnL | |
| A transaction is pending | it changes the chart once it completes | |
| The Portfolio opens for the first time | it shows Not Available until the history is read, and the chart at the next refresh, within a minute | collecting the history never holds back the screen, and today's balance is not drawn into the past |
| A transaction is newer than the history Gem read | it counts at the latest point only, until the history is read again, at most once an hour | |
| The network refuses the history of a very busy address | the coin has no past in the chart, only its balance now | |

## Platform differences

None recorded.

## Rules

- A wallet's history is collected only when its Portfolio opens; nothing goes through wallets in the background.
- A past balance comes only from the changes its network reports; it is never estimated from today's balance, and never built from the transactions Gem recorded, because those can be incomplete.
