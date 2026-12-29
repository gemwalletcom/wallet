# Portfolio

What the wallet was worth over time and what it earned, from the balance it really held at each moment. It counts Bitcoin and the coins built like it (Litecoin, Dogecoin, Bitcoin Cash, Dash, Zcash), and Tron with its tokens, whose networks report every change of an address; other coins join once their full history can be read, in the order of [Balance history](../features/portfolio.md#balance-history).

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
    A[The user opens the Portfolio] --> C[The chart uses the history Gem has]
    A --> B{Do the recorded changes of a coin add up to its balance now?}
    B -->|Yes| F[Nothing moved, its network is not asked]
    B -->|No, or the balance is zero| D[Its balance changes are read again, at most once an hour]
    D --> E[The next refresh of the chart shows them]
```

1. The user taps the 24h change under the wallet's total and the Portfolio opens.
2. The chart shows what the wallet held at each moment, at the price of that moment.
3. Value and PnL in the top corner switch the chart between what the wallet was worth and what it earned over the period.
4. Picking another period redraws the chart for it, and All Time High and All Time Low come from the values on it.
5. Assets lists every coin the wallet holds, the largest first, with its amount, its value now and its share of the wallet.
6. Tapping a coin ticks it and draws the chart, All Time High and All Time Low for that coin only; tapping it again goes back to all coins.

The Perpetuals view of the Portfolio follows [Perpetuals](perpetuals.md), and both charts follow the shared [Charts](../PRODUCT.md#charts) section.

## Expected results

| When | Expected | Why |
|---|---|---|
| The wallet also holds coins whose full history cannot be read | they are left out of the chart and PnL, so the chart can be lower than the wallet's total; Assets still lists them, because their value now is known | a made-up past is worse than a missing one |
| The wallet holds none of the supported coins, or the user taps a coin whose history cannot be read | the chart shows Not Available, and All Time High and All Time Low are hidden | one point is not a history |
| The user received an asset in March | the chart before March does not count it | the chart is the wallet's own history, not today's balance at old prices |
| The user sold or sent all of an asset | its past value stays in the chart | |
| The asset is hidden | it is left out of the chart, as it is left out of the total | |
| The wallet held nothing yet at the start of the period | the chart starts at the first balance | a flat zero line hides the real movement |
| The user adds or takes out funds | the value moves with them, PnL does not | Value is what the wallet was worth, PnL is what the prices earned it |
| The chart reaches the latest point | it shows the balance and the price now, the same value as the coins it counts in Assets | |
| The price of a held asset moves | PnL moves by the balance held then × the price change; it starts at zero with the period | |
| Nothing moves over the period, as with no perpetual trades | the chart is a flat line and the change is zero, for wallets and Perpetuals | zero is a real result; Not Available means the data is missing |
| The user sends or swaps a token | the token leaves, a bought asset arrives, and the network fee comes out of the coin that paid it; a failed transaction costs only its fee | the fee coin's balance really changed |
| The user swaps an asset | PnL keeps what the sold asset earned and goes on with the received one; the network fee is not part of PnL | |
| The Portfolio opens, or the user switches between Portfolio and Perpetuals | the wallet opens on Value, Perpetuals on PnL | |
| A transaction is pending | it changes the chart once it completes | |
| The Portfolio opens for the first time | it shows Not Available until the history is read, and the chart at the next refresh, within a minute | collecting the history never holds back the screen, and today's balance is not drawn into the past |
| A transaction is newer than the history Gem read | it counts at the latest point only, until the history is read again, at most once an hour | |
| The user taps a coin and picks another period, or switches between Value and PnL | the coin stays picked | |
| The user taps a coin, or goes back to all coins | the coin is ticked at once, and the chart, All Time High and All Time Low change in place when the new ones are ready; a chart already seen for this period comes back at once | nothing on the screen jumps |
| The user picks another period | the chart loads, and the sections under it stay where they are | nothing on the screen jumps |
| The picked coin leaves the wallet | the chart goes back to all coins | |
| A coin has no price or no balance | Assets leaves it out | |
| The balance of a coin is zero | its history is read again once an hour | money can come in and go out between two reads |
| An address is so busy that its full history cannot be read | the coin has no past in the chart, only its balance now | half a history would show a wrong balance |
| The changes of a Tron coin do not add up to its balance | the coin keeps the past read before, or has none | a wrong past is worse than a missing one |
| The user stakes or unstakes | only the network fee changes the value | staked coins are still the user's |
| Staking earns rewards | they count at the latest point, and in the past from the moment they were claimed | the network records them only when they are claimed |

## Platform differences

None recorded.

## Rules

- A wallet's history is collected only when its Portfolio opens; nothing goes through wallets in the background.
- A past balance comes only from recorded changes; it is never estimated from today's balance.
- Each network has one source of balance changes: its own history, the transactions Gem recorded, or none. A network uses the recorded transactions only once they add up exactly to the real balance; none does yet, because they can be incomplete.
