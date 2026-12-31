# Product behavior

This is the high-level definition of how the wallet behaves, from the user's side. The principles below apply to every screen, and so do the shared sections after them: numbers, asset logos, the Network Fee, names, asset search, charts, secrets, feature availability and feedback: toasts and haptics. Each area has its own short page under [product/](product/): the success path as steps, a diagram where it reads faster than words, the expected results and the platform differences as tables, and the few rules no table can hold. How the code delivers it lives in [ARCHITECTURE.md](ARCHITECTURE.md); the gaps live in [TODO.md](TODO.md).

Before changing how an area works, read its page. A change that breaks a rule written there is a product decision, not a cleanup: ask first, and update the page in the same change when the intent moves.

## Principles

**Secure.** The user always sees what they are about to sign: amount, recipient, network and fee. Nothing is signed or sent without that screen. A Secret Phrase or private key never leaves the device's secure storage and never reaches a log, a screenshot or an unprotected clipboard. When something security-related is missing or unsupported, the wallet refuses instead of guessing.

**Fast.** Whatever the app already knows shows in the screen's first frame, never after an empty or loading frame; a refresh updates it in place and never blanks the screen. Independent requests start together and none waits for a slower one. When one source fails, the others still show; the failed one keeps its last known values. Speed of use comes first: the app is kept small only where that costs no noticeable speed.

**Native.** Each app looks and feels like a first-class app of its platform: system navigation, sheets, share, paste, biometrics and the user's locale for numbers and dates. A menu, long-press or toolbar, splits its actions into groups with the platform's own divider: copying and opening, then the actions on the item, then anything destructive, last. Both apps follow the same rules and make the same decisions; only the drawing is platform-specific. Where the apps differ, the area's Platform differences table says so and why; any other difference is a bug.

**Simple.** Every screen uses patterns the user already knows: a list of rows, a sheet, a segmented picker, a button that says what it does. The same thing looks and works the same everywhere in the app: one asset row, one address row, one confirmation screen, one way to copy, one way to pick an asset. A new screen copies an existing one rather than inventing a layout. Each screen asks for one decision at a time, shows the outcome where the action happened, and needs no explanation to use. If something needs a tooltip to be understood, the screen is wrong, not the user.

**Smooth.** Scrolling, typing and transitions hold the frame rate. The app never freezes or flickers:

- Everything one change touches appears in the same frame: a total with its rows, a section with its rows, every balance on the screen when balances are hidden or shown.
- A row whose values change is redrawn where it is. It never disappears and comes back, and the rows around it stay put; only a row that appears or goes away moves the rows after it.
- A price update changes only the rows it touches, and only the number that changed animates.
- A result for a wallet or asset the user has already left is dropped, not drawn.

A visible hitch, a flash of empty content, a row that blinks or jumps, two parts of one screen out of step for a frame, or a glimpse of another wallet's data is a defect.

## Look

**Feature symbol.** A screen or sheet that introduces one feature or asks for one decision shows one large symbol from the platform's own set, in the brand blue with no background, above a bold title and a short description, at the size of an info sheet. Every such screen uses this one look so the user recognizes it; a new one copies it rather than drawing an icon.

### Sheets

Every sheet has the same buttons in the same places, so the user always knows whether a change was kept.

| When | Expected | Why |
|---|---|---|
| A sheet opens | Close on the left, which closes it and saves nothing | looking never changes anything |
| The sheet holds something the user can change, such as a swap's Details, Network Fee, a filter or a wheel of values | Done on the right as well, which saves the change and closes the sheet; it is off until the change can be saved | nothing is saved by leaving |
| The user picks from a list opened inside a sheet, such as Providers on a swap's Details | the list is a page with a back arrow; the pick shows on the page before and is saved with Done | |
| The user swipes a sheet down, taps outside it, or goes back on Android's first page | the same as Close | |
| The sheet is only a list to pick one row from, such as Providers on Buy, Wallets, Networks on Receive, a position's Leverage or Select Asset | only Close; a tap on a row is the choice, and closes the sheet or opens what was picked | Done would ask for the same choice twice |
| The sheet leads to a signature or runs a task, such as Auto Close on an open position or Add Node | Close, and a named button at the bottom instead of Done | the button says what happens next |

## Numbers

Both apps write every number the same way. The examples are in US English and US dollars; separators and where the currency symbol goes follow the user's locale, and in a right-to-left language a sign stays in front of its number, so `-3 ADA` never reads `ADA 3-`.

### Money

Fees, prices, balances and every other value in money. Money always shows its cents, so it never reads `$0.9`, and it is rounded to the nearest.

| Value | Shows as | Rule |
|---|---|---|
| 1234.5 | `$1,234.50` | two places from $0.99 |
| 1 | `$1.00` | |
| 1.89999 | `$1.90` | rounded to the nearest |
| 0.9 | `$0.90` | under $0.99, at least two places |
| 0.5 | `$0.50` | |
| 0.1235 | `$0.1235` | and up to four significant digits |
| 0.0039 | `$0.0039` | |
| 0.00000783 | `$0.00000783` | |
| 0 | `$0.00` | also anything under $0.0000000001 |
| 5 | `+$5.00` | a gain or a loss shows its sign |
| -1.2 | `-$1.20` | |

**In list rows:** the wallet's assets, asset lists, stake and perpetual markets. A row has no room for `$0.00000783`.

| Value | Shows as | Rule |
|---|---|---|
| 0.0345 | `$0.0345` | as above |
| 0.00000783 | `<$0.0001` | under $0.0001 |

**Totals and payments:** the wallet total and its gain or loss, Buy and Sell amounts and a perpetual's margin. They are counted in cents.

| Value | Shows as | Rule |
|---|---|---|
| 1234.56 | `$1,234.56` | always two places |
| 0.9 | `$0.90` | |
| 0.004 | `$0.00` | |

**Large values:** market cap, fully diluted valuation and trading volume.

| Value | Shows as | Rule |
|---|---|---|
| 1235999 | `$1.24M` | shortened from $100,000 |
| 2450000000 | `$2.45B` | |
| 99999 | `$99,999.00` | under it, as money |

### Amounts

Coin and token amounts. An amount is cut, never rounded up, so the wallet never shows more than the user has. It drops trailing zeros: an amount is not money, and `5.20 ATOM` adds nothing.

| Value | Shows as | Rule |
|---|---|---|
| 1239999 | `1,239,999 ATOM` | from 1, up to two places |
| 5.205516 | `5.2 ATOM` | |
| 1 | `1 ATOM` | |
| 0.1992 | `0.1992 ATOM` | under 1, up to four significant digits |
| 0.099999 | `0.09999 ATOM` | cut, not rounded up |
| 0.00000546 | `0.00000546 ATOM` | |

**On Confirm:** the amount sent and balance changes.

| Value | Shows as | Rule |
|---|---|---|
| 12.345678 | `12.345678 USDC` | up to eight places |
| 1.234567890123 | `1.23456789 ETH` | cut, not rounded up |
| 0.000000000123456 | `0.0000000001234 ETH` | a smaller amount keeps its first four digits |

**Exact:** approval amounts on Confirm, so the user sees exactly what they sign.

| Value | Shows as | Rule |
|---|---|---|
| 1234.567891 | `1,234.567891 ETH` | every digit |
| 0.000021 | `0.000021 ETH` | |

**In list rows:** the wallet's assets, activity, stake and supply.

| Value | Shows as | Rule |
|---|---|---|
| 267123.456 | `267.12K BTC` | shortened from 100,000 |
| 5.205516 | `5.2 BTC` | from 0.1, up to two places |
| 0.0345678 | `0.0345 BTC` | under 0.1, up to four places |
| 0.00001 | `<0.0001 BTC` | under 0.0001 |

### Percentages

| Value | Shows as | Used for |
|---|---|---|
| 2.5 | `+2.50%` | a change: price change, profit and loss, funding rate |
| -2 | `-2.00%` | |
| 5 | `5.00%` | a rate: APR, slippage |
| 0.08 | `0.08%` | |
| 5 | `5%` | a preset the user picks, such as a price alert step |
| 2.5 | `2.5%` | |

### Other numbers

**Gas prices in Gwei, exchange rates and chart candle prices**

| Value | Shows as | Rule |
|---|---|---|
| 3456.789 | `3,456.79` | two places from 0.99 |
| 24 | `24.00` | |
| 0.123456789 | `0.1235` | under 0.99, up to four significant digits |
| 0.000838216 | `0.0008382` | |

**Leverage**

| Value | Shows as | Rule |
|---|---|---|
| 5 | `5x` | up to two places |
| 2.5 | `2.5x` | |

### Where each format is used

- **A row is a glance.** List rows (the wallet's assets, asset lists, Activity, delegations) use the list-row formats: cut to fit, dust as `<0.0001`, large values shortened.
- **A screen about one thing reads in full.** The asset screen, transaction details, delegation details and the amount being typed use the regular formats.
- **An approval is exact.** On Confirm, approval amounts show every digit; the amount sent and balance changes read up to eight places, and the Network Fee uses the regular format.
- **Totals count cents.** The wallet total and its gain or loss, Buy and Sell amounts and a perpetual position's margin always show two places.
- **Market sizes shorten.** Market cap, valuation, volume and open interest read `$1.24M`.
- **A change carries its sign, a level does not.** Price change, profit and loss and Price Impact show `+` or `-`; APR, Slippage and fees never do.
- **Numbers that should add up share one precision.** When the usual precision would show two of them the same, both are cut to the places of the difference.
- **One value, one format.** A price, a profit and loss or a volume reads the same on every screen; a different format for the same value is a bug.

| Where | Shows | Format | Example |
|---|---|---|---|
| Wallet header | the total and its gain or loss | Money, totals | `$1,234.56` `+$5.00 (2.50%)` |
| Asset, Activity and delegation rows | balance, price, value, amount | Amounts and Money, in list rows | `0.0345 BTC` `267.12K BTC` `<$0.0001` |
| Asset screen | balance and its value, price and its change | Amounts, Money, change | `5.2 ATOM` `$1,234.50` `+2.50%` |
| Asset market stats | market cap, valuation, volume | Money, large values | `$1.24M` |
| Asset market stats | circulating, total and max supply | Amounts, in list rows | `267.12K BTC` |
| Transaction details | amount, its value, Network Fee | Amounts, Money | `-0.1992 ATOM` `$1,234.50` `0.000021 ETH` |
| Amount entry and Swap | available balance, the value of what is typed | Amounts, Money | `5.2 ATOM` `$1,234.50` |
| Swap details | Rate; Price Impact; Slippage | rate; change; rate | `3,456.79 USDC` `-2.00%` `0.50%` |
| Confirm | the amount sent and its value | Amounts, on Confirm; Money | `12.345678 USDC` `$12.34` |
| Confirm | swap amounts, Network Fee | Amounts, Money | `0.1992 ATOM` `$0.0731` |
| Confirm | balance changes | Amounts, on Confirm | `-0.00222749 BNB` |
| Confirm | approval amount | Amounts, exact | `1,234.567891 ETH` |
| Balance or Network Fee required sheet | what is required, what is available, what is missing | Amounts, cut to the missing amount's places when they would read the same | `0.0664881778 ETH` `0.0664880466 ETH` `0.0000001312 ETH` |
| Stake and Earn | APR | rate | `5.00%` |
| Buy and Sell | the amount paid or received | Money, totals | `$100.00` |

## Asset logos

Every list, header and sheet draws an asset's logo the same way. The logos that ship with the app show at once; any other logo is loaded.

| When the asset is | Expected | Why |
|---|---|---|
| A network's coin | its logo, at once | |
| ETH on an Ethereum layer 2, such as Base | the Ether logo with the network as a badge | the coin is ETH; the badge tells the networks apart |
| A token | its logo with its network as a badge | |
| USDT, USDC, USDS, USDe, USD1, USDG or PYUSD on a network its issuer deploys it to; USDT0 counts as USDT | its logo, at once | these are the tokens most users hold, so they never wait for a logo |
| USDT or USDC on BNB Smart Chain | its logo, at once | it is the USDT and USDC users hold on BNB Smart Chain, though Binance issues it |
| Any other token, bridged copies included, such as `USDC.e` | its logo once loaded, and its token standard, such as `ERC20`, until then | only a logo that ships with the app can show at once |

## Network Fee

Confirm and Transaction details show the Network Fee the same way.

| When | Expected | Why |
|---|---|---|
| The fee's coin has a price | Network Fee shows its value only: `$0.01` | the value is the number the user weighs |
| The fee's coin has no price | the fee in that coin: `0.000021 ETH` | |
| There is not enough of the coin that pays the fee | the fee in that coin above its value: `0.0000129 BNB` over `$0.01` | that is the amount the user has to add |
| The user can pick which asset pays the fee | its value and the asset: `$0.01` with `USDC` | |
| There is not enough of the coin that pays the fee, or of the asset sent, on any network | the explanation offers Buy, Swap and Receive for that asset; Swap opens with that asset to receive and pays with the most valuable held asset, in the wallet's order, that can cover its own network fee: it pays its fee itself or the wallet holds its fee asset, which is never the coin being bought; nothing found leaves the pay side to the user | a token on the same network needs that coin to move, so swapping it for the coin led back to the same explanation; ranking by value leaves a small coin kept only for gas below the assets the user holds as money |
| The user taps Network Fee on Confirm | the fee in its coin above its value, and faster, slower or custom fees where the network allows | |
| Confirm fails to load after an earlier load found fee options | the row reads `-` until a fee loads and still opens those options, showing the last fee that loaded; picking another fee loads again | the fee the user picked can be what made the load fail, and Try Again would only repeat it |
| The user picks another fee, or another asset to pay it | the sheet shows the pick, and Done loads Confirm with it; another asset's fee shows once Confirm loads | a fee worked out in the asset before would be wrong |
| Confirm refreshes while the user types a custom fee | the typed value stays until they confirm it or leave the custom fee screen | a refresh never takes back what the user typed |
| The fee rows are built on an EVM network | what the network is expected to charge: its current base fee plus a tip; the transaction is signed to allow up to double that base fee, and the balance must cover that room | the base fee can rise by up to 12.5% per block and Confirm refreshes once a minute, so without room a transaction that misses the next block gets stuck; the user pays only the actual base fee, so the room is never charged |
| The user sends the most of the network's own coin on an EVM network | the transaction is signed with no room above the base fee, except 5% on Arbitrum and Robinhood | room above the base fee would stay behind in the wallet |
| The fee rows are built on Ethereum | Normal adds a small tip, above a fifth of the tips in recent blocks; Fast adds a tip above 70% of them, and pays at least 10% more than Normal | Normal stays cheap and goes in whenever a block has room; in a full block, Fast pays more than most transactions, so it is not left out |
| The user sets a custom fee on an EVM network | two fields in Gwei that open empty with what Normal signs as the placeholder: Base Fee, the most they agree to pay the network, never under the base fee Normal signs; and Priority Fee, the tip, never under the network's minimum tip; an empty field means the suggested value and keeps following the network after a refresh, only typed values are kept; each field is capped at ten times the Normal price; a network whose base fee is zero (BNB Chain) shows only the Priority Fee field | a custom fee never has less headroom than Normal, so it does not get stuck more easily, and the tip is what makes it faster |
| A transaction holds some of the fee's coin only while it runs | the Network Fee leaves it out and tapping Network Fee lists it as Reserved, after the fee's own parts; the balance must keep it after the fee, in place of the network's minimum balance and with Max too, or Confirm asks for it as the minimum balance | the network gives it back when the transaction ends, so it is never charged |
| Transaction details show the fee | as on Confirm: `$0.01`, or without a price `0.000021 ETH`; a tap shows `0.000021 ETH` over `$0.01` | the fee the user approved reads the same afterwards |

## Network minimums and activation

Some networks require a balance to keep an account open, a minimum payment to activate a new account, or native coins to create a token account. These are the amounts the wallet uses:

| Network | Requirement | Amount |
|---|---|---|
| Polkadot Asset Hub | Minimum remaining balance | 0.01 DOT |
| Solana | Minimum remaining balance | 0.0003296 SOL |
| Solana | New account activation | 0.0003296 SOL |
| Solana | Recipient token account creation | 0.000754475 SOL |
| Solana | Recipient Token-2022 token account creation, the largest account any token can require | 0.000831725 SOL |
| Solana | New stake account rent | 0.0008446 SOL |
| XRP | New account activation and base reserve | 1 XRP |
| XRP | Additional reserve per owned object, including a token trust line | 0.2 XRP |
| Stellar | New account activation | 1 XLM |
| Stellar | Base reserve, kept twice for the account and once for each trustline, offer, signer, data entry or entry it sponsors, less each entry another account sponsors for it | 0.5 XLM |
| Algorand | New account activation | 0.1 ALGO |
| Tron | New account creation charge | Network's current charges and the sender's bandwidth |

| When | Expected | Why |
|---|---|---|
| Spending a native coin, other than Max, would leave less than its minimum balance after the fee | it is refused and the minimum is shown | the network can remove an account below its minimum and the remainder can be lost |
| The user picks Max | the minimum remaining balance check is skipped; reserved balances stay unavailable | the user can empty an account where the network allows it |
| A native coin send or payment to a new account is below its activation amount | it is refused and the required amount is shown | the recipient's account cannot be created with that amount |
| A Solana token transfer needs a recipient token account | its creation amount is included in the Network Fee | the sender funds the new token account |
| A Solana stake creates its stake account | its rent is included in the Network Fee and the full amount entered is staked | the network stakes only what the account holds above its rent and requires at least 1 SOL staked |
| A Tron token send, approval, swap or dapp contract call | the Network Fee counts bandwidth for the whole transaction, its call data included | the network charges every byte unless the wallet's free or staked bandwidth covers the whole transaction, and a swap is larger than the daily free bandwidth |

Account reserves are excluded from the available balance. Algorand reports its account's reserve, which can grow with its assets. A Stellar account with one trustline keeps `1.5 XLM`. Amounts a Stellar account offers for sale on the network's exchange are excluded from the available balance of XLM and of tokens until the offer fills or is cancelled; amounts it offers to buy are not. Tron account creation is included in the Network Fee using the network's current charges and the sender's bandwidth.

## Names

Wherever the user types an address (Send, Import Wallet, Contacts), a name such as `vitalik.eth` can stand in for it.

| When | Expected | Why |
|---|---|---|
| A registered name is longer than 20 characters | it resolves according to its name service’s rules | name services have different length rules |
| Any part of a name between dots is longer than 24 characters, such as an address with `.crypto` added | not found | every address is at least 25 characters, and anyone can register an address as a name and point it at their own |
| A typed name is not registered, or has no address for the network | not found | a name never becomes an empty or zero address |
| An ENS name (`.eth`, `.com`, `.xyz`, `.dev`) with characters beyond a–z, 0–9 and hyphen, such as an emoji | not found | ENS keeps records under the Unicode name; its punycode form is a different name anyone can register |
| An ENS name is sent to on an EVM network other than Ethereum | the address its owner set for that network, or the owner's address for all EVM networks; otherwise not found | its Ethereum address can be a smart wallet that does not exist on the other network (#1692) |
| An ENS address record is stored offchain | it resolves after the resolver contract verifies the offchain response | an offchain response alone never supplies the recipient |
| An ENS offchain lookup fails or its proof is rejected | an error, not a missing name | an unverified address is never used |
| A `.sol` name is typed while SRS resolution is paused | not found | `.sol` is never guessed from `.sns`; the two names can have different owners |
| The name service cannot be reached | an error, not a missing name | |

## Asset search

Wallet search, every asset picker and its recents match typed text the same way.

| When the user types | Expected | Why |
|---|---|---|
| Part of a name or symbol: `teth`, `usd` | every asset whose name or symbol contains it | |
| A network: `ethereum` | that network's coin, ETH, and not its tokens | otherwise one word lists every token on the network |
| Part of a contract address: `0xdac17` | the token with that contract | |

## Charts

| When | Expected | Why |
|---|---|---|
| The price chart or a portfolio chart cannot load | it shows that there is no data; only being offline shows an error | server text is not written for users |
| The user pinches the price chart or a candlestick chart | it zooms toward the newest point while that point is on screen, and around the fingers once panned back, down to 14 points on screen; a zoomed chart pans back in time with a swipe; pinching out stops at the whole period | the newest point is what the user watches, and fewer points stop reading as a trend |
| The user touches the price chart or a candlestick chart | a short hold shows the point under the finger; a sideways slide shows it at once while the chart is not zoomed and pans a zoomed chart; a drag that starts upright scrolls the page, and once the point shows the page stays put; a second finger hides the point | the price is read by sliding along the line; the short hold lets a pinch or a page scroll start without the point flashing |

## Secrets

A Secret Phrase or private key shows when a wallet is created and from "Show Secret Phrase" or "Show Private Key".

| When | Expected | Why |
|---|---|---|
| The user copies the Secret Phrase or private key | it leaves the clipboard after one minute and is kept off other devices; whatever the user copies after it stays | only a secret is dangerous to leave behind |
| The user copies an address or anything else | it stays until something replaces it | only a secret is dangerous to leave behind |
| A screenshot of a secret is detected, or the screen's info link is opened | the warning and the help page name the secret on screen: the Secret Phrase or the private key; entering an address shows no warning | phrase wording on a key screen misled users (#1394) |

| When | iOS | Android | Expected |
|---|---|---|---|
| The user takes a screenshot of the Secret Phrase or private key screen, of the quick test that confirms a new Secret Phrase, or of Import with a Secret Phrase or private key entered | the screenshot is taken without the words or key, and the user is warned | the screenshot is blocked | Intentional |
| An accessibility service reads the Secret Phrase, private key or quick test | VoiceOver reads them; no other app can read the screen | from Android 14 only accessibility tools such as TalkBack read them; below 14 they are hidden from every accessibility service | Intentional: other services, which malware uses to steal phrases, read nothing; below 14 Android can't tell a tool from other services |

- The Secret Phrase and private key screens and the quick test hide their content during screen recording and whenever the app is not active, also from VoiceOver. Import and the QR scanner it opens hide the same way, so a scanned Secret Phrase or private key stays out of recordings and the app switcher. On iOS the words and key, and the text typed or pasted into Import, are drawn in a secure layer that the system leaves out of screenshots, recordings and mirroring (GEM-01-018); the QR scanner's camera view is not, so a screenshot of it keeps the scanned code. If that secure layer is unavailable, the words and key show as before and a screenshot is still warned about: hiding them would leave Copy, which puts the secret on the clipboard, as the only way to read it, and would stop wallet creation at the quick test.
- On Mac the secure layer, the recording state and the screenshot warning are unavailable, so while one of these screens or Import is shown, the app asks macOS to leave its windows out of screen capture. This is best effort: it relies on a legacy window setting that macOS 27 honors for screenshots, recordings and ScreenCaptureKit, but a capture app or a later macOS may not, so a recording or screen share can still show the words or key.

## Feature availability

If an action is unavailable, show the Not Available sheet and stop. Learn More opens [regional availability](https://docs.gemwallet.com/faq/feature-availability/). The sheet names the country the config was decided for, detected from the IP address and named in the device language, and says the region comes from the IP address, so a VPN or travel explains a result the user did not expect.

| Feature | Show the sheet when |
|---|---|
| Buy | Opening the Buy screen: the quotes area shows the Not Available notice, which opens the sheet |
| Sell | Opening the Sell screen: the quotes area shows the Not Available notice, which opens the sheet |
| Swap | Continue / Swap on the Swap screen, before preparing the trade |
| Perpetuals | Deposit, Long, Short, Increase or Reduce before the amount screen; Modify before the options |
| Staking | Stake on the staking screen or on a delegation, before opening the amount screen |
| Rewards | Invite Friends, before opening the share sheet |

Load config at startup and use the stored flags for actions. Features default to enabled until config is loaded. Keep quotes visible, and Withdraw and Close available.

## Feedback

The app answers what the user just did with a toast, a haptic or both: pinning an asset shows a toast, sliding along a chart ticks, and a scanned QR code that cannot be read shows the reason and plays an error haptic.

### Toasts

A toast is the short message at the bottom of the screen that confirms what the user just did, or says why it failed. Each area lists the toasts it shows in a Toasts section on its page, and the ones no area owns are below. Anything not listed shows no toast.

```mermaid
flowchart LR
    A[The user acts] --> B{Does the screen stay open?}
    B -- yes: pin, copy, add a token --> C[Toast on that screen]
    B -- no: Confirm or the contact editor closes --> D[Toast on the screen the user lands on]
```

The emoji in a Toast column stands for the icon the toast shows:

| Icon | Means |
|---|---|
| ✅ | done |
| ❌ | failed, with the reason |
| 📌 | pinned or unpinned |
| ➕ | added to the wallet |
| 🔔 | price alert |
| 📋 | copied |
| 🌐 | connecting or loading |

| When | Toast | Shows on |
|---|---|---|
| An address is copied | 📋 Copied: Ethereum (0x12…34) | where it was copied |
| The Secret Phrase is copied | 📋 Copied: Secret Phrase | Show Secret Phrase |
| A private key is copied | 📋 Copied: Private Key | Show Private Key |
| Any other value is copied | 📋 Copied: 0x5f…e3 | where it was copied |
| A link or a notification cannot open | ❌ the reason | any screen |
| A scanned QR code cannot be read | ❌ Failed to decode the QR code. Please try again with a different QR code. | the scanner |

| When | iOS | Android | Expected |
|---|---|---|---|
| A value is copied | 📋 Copied: Ethereum (0x12…34) | Android 13 and newer show the system's own clipboard notice; older versions toast "Copied to clipboard" | Intentional: Android already confirms every copy |

- A toast confirms or explains; it never asks for a decision. Anything the user must act on is an alert or a sheet.
- A toast reuses the words the user tapped or already saw: a menu item, a button, an action's name. No toast has wording of its own.
- A transaction never shows a toast: its Pending row in Activity and its push say how it went. Only an action that leaves no transaction to follow, such as a perpetual order, shows one after Confirm.
- When the screen the action happened on closes, the toast shows on the screen the user lands on, whichever it is; it is never lost because that screen has nowhere to show it.
- A failure shows ❌ with the reason; a success never shows ❌.

### Haptics

A haptic is the short vibration that confirms what the user's finger just did, or warns before a step that is hard to take back. Anything not listed has no haptic.

| Haptic | Means |
|---|---|
| Success | it worked |
| Error | it did not work |
| Warning | the next tap is hard to take back |
| Tap | a control moved under the finger |
| Tick | the value under the finger changed |

| When | Haptic | Why |
|---|---|---|
| A value is copied | Success, with its toast | |
| The user taps the wallet balance to hide or show it | Tap | |
| The user slides along the price chart, a portfolio chart or a candlestick chart | Tick each time the point under the finger changes, not when it first shows | the first point shows on its own; a tick marks each step after it |
| The user taps a word that is not the next one on "Confirm", in [Onboarding](product/onboarding.md) | Error, and the word shakes | |
| A scanned QR code cannot be read | Error, with its toast | |
| Any Paste finds nothing on the clipboard | Error | nothing else shows that the tap did nothing; a copied Secret Phrase leaves the clipboard after a minute or once it is pasted, so this happens on real devices |
| An alert asks to confirm a step that cannot be undone or changes money: deleting a wallet or a node the user added, a high Price Impact on Swap, Modify on a perpetual position | Warning | it marks the one tap to think about; an action with no confirmation, such as disconnecting a dapp, has none |
| Confirm sends or signs a transaction | Success | the one moment money moves; the transaction itself still shows no toast |
| Confirm fails to send | Error, with its alert | |
| Import finds the Secret Phrase, private key or address invalid | Error, with the error | the error marks the wrong words, so the field does not shake |

- A haptic only answers the user's own touch; a refresh, a price change or a push never plays one.
- Typing, scrolling and plain buttons have none, so a haptic keeps its meaning. Validation while the user types is silent; only a tap that fails plays Error.
- Leverage, price alerts and dapp connections play none: they already show their result, and a haptic on every success stops meaning anything.
- The system's own haptics, on a long-press menu, Face ID or pull to refresh, are never doubled.

## Areas

- [Onboarding](product/onboarding.md) — create a wallet, import a wallet, and what happens right after
- [Wallet](product/wallet.md) — the wallet screen, balances, search, and the wallets list: switching, pinning, rename, avatar, secrets, delete
- [Portfolio](product/portfolio.md) — what the wallet was worth over time, and where its balance history comes from
- [Assets](product/assets.md) — the asset screen with its price chart and market data, manage tokens, recent assets
- [Explore](product/explore.md) — market figures and short lists of assets in their own tab
- [Transfer](product/transfer.md) — send, recipient, amount, confirm, and scanned payment codes and links
- [Transactions](product/transactions.md) — activity, filters, transaction details, pending tracking
- [Swap](product/swap.md) — quotes, providers, slippage, price impact, approval
- [Buy and Sell](product/fiat_connect.md) — buy and sell through providers
- [Stake](product/stake.md) — validators, stake, unstake, rewards, earn
- [Perpetuals](product/perpetuals.md) — markets, positions, leverage, take profit and stop loss
- [NFT](product/nft.md) — collections, an NFT's details and actions, unverified collections
- [WalletConnect](product/wallet_connector.md) — connecting dapps, requests, signing, WalletConnect Pay
- [Price Alerts](product/price_alerts.md) — alerts on an asset's price
- [In-app Notifications](product/in_app_notifications.md) — the notifications list in Settings
- [Settings](product/settings.md) — preferences, security and lock, push notifications, networks, about, app update
- [Contacts](product/contacts.md) — saved addresses and the recipient picker
- [Rewards](product/rewards.md) — referral codes, points, redeeming
- [Support](product/support.md) — support chat and help

## Writing a page

One page per area, named after the area's feature module on both apps (`product/<android_module>.md`, [Cross-Platform Awareness rule 7](../skills/cross-platform-awareness.md)); only the Portfolio has its own page while its screen stays in the wallet module. Use the product's own names from the app strings. No internals, no code, no test names. A page has, in order:

1. One sentence on what the area is for, and at most two diagrams of the main flow with one-line labels.
2. **Steps:** the success path as numbered user stories, one line each.
3. **Expected results:** a `When | Expected | Why` table, one row per situation, with example values in the app's wording (`$0.01`, `0.000021 ETH`, "Not supported"). A rule someone might simplify away becomes a row, and its reason goes in Why.
4. **Platform differences:** a `When | iOS | Android | Expected` table with every recorded difference in the area; an intentional one says Intentional, an open one names the [TODO.md](TODO.md) item that removes it, and a page without any says "None recorded."
5. **Rules:** only the always and never invariants that no single situation triggers, one line each with its reason.

A rule that holds in more than one area lives once in a shared section of this page, and each area points to it instead of repeating it. A page with more than one flow gives each flow its own steps and table. Transfer ([transfer.md](product/transfer.md)) is the worked example. Edge cases and open questions stay in [TODO.md](TODO.md).
