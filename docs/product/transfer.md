# Transfer

Send an asset to an address, a name or a contact, or pay a scanned QR code or payment link, with one confirmation screen that shows everything before it is signed.

## Send

```mermaid
flowchart LR
    A[Send] --> B[Pick asset] --> C[Recipient] --> D[Amount] --> E[Confirm] --> F{Approve?}
    F -- authenticate --> G[Sent] --> H[Pending in Activity] --> I[Confirmed]
    F -- cancel --> C
```

1. The user taps Send on the wallet screen or an asset and picks the asset to send.
2. Recipient: the user pastes or types an address or a name, scans a QR code, or picks a contact or one of their own wallets; a memo field appears on networks that use one.
3. Amount: the user types in crypto or in fiat and switches between them, or taps Max, which keeps the network fee back on a native coin; the available balance is shown.
4. Confirm shows the amount with its value, the recipient with its name when known, the network, the Network Fee, the wallet, and any warning from the simulation of the transaction.
5. The user confirms with the device's authentication; the transaction is sent and the app returns to where Send started.
6. The transaction appears at once as Pending in Activity and on the asset, and its balance updates when the network confirms it.

Confirm is always in one of these states, for a send and for everything else confirmed on this screen:

```mermaid
stateDiagram-v2
    state "Load failed" as Failed
    state "Ready to confirm" as Ready
    state "Prompt open" as Prompt
    [*] --> Loading: Confirm opens
    Loading --> Ready: loaded
    Loading --> Failed: could not load
    Failed --> Loading: Try Again or pulled down
    Ready --> Loading: refreshed, or a new fee or asset
    Ready --> Prompt: Confirm tapped on a protected wallet
    Ready --> Sending: Confirm tapped on any other wallet
    Prompt --> Sending: owner confirmed
    Prompt --> Ready: cancelled or phone locked
    Sending --> Ready: send failed
    Sending --> Sent: accepted, even in part
    Sent --> [*]
```

| When | Expected | Why |
|---|---|---|
| A typed name is registered for the network | it resolves to that address while typing | |
| An Aptos address is not `0x` followed by 64 hex digits, or one of the reserved addresses `0x0` to `0xf` | "Invalid address" wherever an address is typed, pasted or scanned | a shortened or Ethereum address would be padded with zeros into an account no one controls |
| A mixed-case EVM address has an invalid checksum | "Invalid address" wherever an address is typed, pasted or scanned | a typo must never turn into another account; single-case addresses are accepted |
| A TON address is marked for testnet or names a workchain other than 0 or -1 | "Invalid address" wherever an address is typed, pasted or scanned | sending on mainnet to an address meant elsewhere can strand the funds |
| The recipient is one of the user's own wallets or a contact | Confirm shows its name alone; a tap shows the address | the user gave that name |
| The recipient has any other name, such as `vitalik.eth` | the name with the short address beside it | a name the user did not give could imitate another address |
| The recipient is flagged | "Suspicious address" with one line on why, under the amount; Confirm stays disabled and tapping the warning opens its explanation again | retrying would only find the same flag |
| The token sent or swapped is flagged and the recipient is not | "Suspicious Asset" under the amount; Confirm stays disabled and tapping the warning opens its explanation again | the warning names what was flagged; a swap within one network is checked on the token it receives as well as the one it pays |
| The account that pays, or the one a swap pays into, is controlled by another key | its account warning opens over Confirm before anything loads, and Confirm stays disabled; the same for a send, swap, stake, NFT, payment link, perpetuals order and dapp transaction | this wallet cannot sign for the account, and a swap into it would hand the funds to whoever holds the other key |
| An XRP recipient's account requires a destination tag and none is entered | the required memo explanation | the account says so on the ledger, and the network refuses a payment to it without one |
| The balance can't cover the amount and the Network Fee, on any network | Insufficient Balance | the user sees what to fix, never a network error |
| A pending send has spent Bitcoin-family coins the wallet still shows | Confirm counts only the coins left unspent: Insufficient Balance when they can't cover the amount and the Network Fee, and Max sends what they hold less the fee; the Network Fee options stay open | the balance updates only when the network confirms, but only unspent coins can be signed |
| A Bitcoin-family coin is a mining reward that has not matured: under 100 confirmations, 240 on Dogecoin | the balance shows it as Pending, not Available, and a send never spends it: Insufficient Balance when the other coins can't cover the amount and the Network Fee, and Max sends what they hold less the fee | the network rejects a send that spends it before it matures |
| A Bitcoin-family wallet holds many small coins beside large ones | a send spends the largest coins first, so it uses as few as it can; Max still spends them all | every coin spent adds to the Network Fee, so starting from the small ones raised the fee many times or left too little to cover the amount |
| An earlier Ethereum send from the same address is still pending | the next send takes the first nonce no pending send holds, so both go through; a send holds its nonce for five blocks and at least a minute, and a payment signature holds none | the network counts only mined transactions, so reusing a pending send's nonce would replace it or be rejected; a send still pending after that is stuck or was dropped, so the next send takes its nonce and replaces it instead of waiting behind it |
| Some Cardano coins also hold a token | Confirm counts only the coins without a token: Insufficient Balance when they can't cover the amount and the Network Fee, and Max sends what they hold less the fee; the balance still shows all the ADA | Gem sends only ADA, and the network refuses a transaction that spends a coin without passing its token on |
| Some SUI sits in coins and some in the address balance, where other Sui wallets and apps now send it | a send or stake draws on both, and Max sends all of it less the Network Fee | the balance shows both, so a send must be able to spend both |
| An Aptos address sends for the first time, so the network has no account for it yet, as after an exchange withdrawal | the send signs the higher gas limit the network asks of a first transaction, but the Network Fee shown and charged is the gas the transaction uses, so Max leaves nothing behind; when the balance can't cover that gas limit, the Network Fee shows all of it and the send stops at Insufficient Balance | the network refuses a first transaction whose gas limit can't pay for creating the account, and charges only the gas used |
| A Bitcoin-family amount, or what Max would send, is under the dust limit | the dust explanation | the network rejects such a small output |
| The user taps twice on the way to Confirm, from any screen | one Confirm opens | a second one left underneath could send the same transfer again |
| Confirm stays open | it loads again every `1 minute`, or when the loaded transaction expires if that comes sooner: about every `30 seconds` on Solana | the network rejects an expired transaction |
| The user pulls Confirm down | it loads again at once, even when the minute is not up, the last load failed, or a payment waits for verification | the timer leaves a failed load and a waiting verification alone, but a pull is the user asking for a new answer, such as after verifying elsewhere |
| Confirm loads with a problem the user can act on: not enough balance or network fee, dust, a required memo, a risky transaction | its explanation opens by itself, once per problem; a refresh leaves it as the user left it, and Retry or a different problem opens it again | the user sees what to do before looking for it |
| Any other load error | it stays in the error row | |
| The simulation cannot answer | sending is not blocked | |
| The simulation finds a risk | the risk shows before the user confirms | |
| Confirm shows the amount sent | up to eight decimals, cut rather than rounded up, so `12.345678 USDC` reads in full and an ETH amount stops at the eighth; a smaller amount keeps its first four digits | two decimals hid part of a six-decimal stablecoin payment; eighteen ETH decimals would not fit, and what they hide is worth a fraction of a cent |
| The simulation predicts balance changes | each amount reads like the amount sent: up to eight decimals, cut rather than rounded up | eighteen decimals do not fit the row, and a number cut in the middle cannot be read |
| Confirm is sending | the Network Fee and payment asset rows keep their arrow but do not open until the send ends; the payment asset row also waits while Confirm loads | a new fee or asset would reload Confirm and offer it again while the first transaction is still being sent; the rows keep their look so nothing flickers |
| A payment link offers several coins and the user picks one on another network | the Network Fee goes back to its default; a coin on the same network keeps the fee the user set | a fee set for Ethereum is many times too high on a cheaper network |
| The user taps Confirm on a protected wallet | Face ID, Touch ID or the device passcode is asked once, after the tap fixes the shown amount and Network Fee and before any key is read | the user approves exactly what the screen shows, and a refresh can't change it under the prompt |
| The user leaves Confirm while it is sending | a dapp's request can't be closed until the send ends; any other send still runs to its end: an accepted transaction is recorded in activity, and a payment that only needs a signature is reported to the merchant; the screen the user went to stays open | stopping halfway could leave a transaction on the network with no activity row, and the user would send it again |
| The user cancels Face ID, Touch ID or the passcode after Confirm, or the phone locks while it is asked | Confirm stays open with no error, and a tap asks again | nothing was signed, and the system already shows a failed attempt |
| Sending fails after Confirm | an error alert; the fee and amounts stay and the button stays Confirm, so a tap sends again | Try Again is only for a failed load |
| A send of several transactions fails after the network accepted one of them | an error alert; Confirm stays disabled, the Network Fee and payment asset rows stay closed, and the accepted transactions show in activity | sending again would repeat the accepted ones; a new Confirm sends only what is still missing |
| The network rejects the sent transaction | the network's own reason | it is often the only explanation there is |
| A Dash payment is sent | Pending until it is mined | the provider does not report InstantSend locks yet |
| The system closes the app during Send, Swap or Stake | the flow starts again from the screen that opened it | a restored Confirm could sign a stale transfer |

Names, the Network Fee, and account requirements follow the shared [Names](../PRODUCT.md#names), [Network Fee](../PRODUCT.md#network-fee), and [Network minimums and activation](../PRODUCT.md#network-minimums-and-activation) sections.

## Scanned codes and payment links

```mermaid
flowchart LR
    A[Scan or paste] --> B{What is it?}
    B -- complete payment --> C[Confirm]
    B -- address without an amount --> H[Amount] --> C
    B -- required memo missing --> D[Recipient screen to complete]
    B -- plain address on several networks --> E[Pick the asset] --> B
    B -- WalletConnect Pay link --> F[Merchant request review] --> C
    B -- WalletConnect code --> G[Connection proposal]
```

Supported codes: a plain address; Bitcoin, Litecoin, Bitcoin Cash, Dogecoin, Dash and Zcash payment codes (amount, label); XRP with a destination tag; Ethereum coin and token transfers; Solana Pay; TON coin and token transfers with a comment; WalletConnect Pay links. The scanner reads them from the camera or a picked image.

| When the code is | Expected | Why |
|---|---|---|
| A complete payment: asset, amount and, where required, memo | Confirm opens directly | nothing is left to ask |
| An address without an amount | the amount screen | |
| An amount with more decimals than the asset has | the amount screen, with the amount dropped | an amount is never rounded |
| A payment code's amount | the amount field in the device's number format, with its exact value | "0.001" read with a comma decimal separator would become 1 |
| For a network that uses a memo, without one | the recipient screen | |
| With a memo, for a network that does not use one | the memo is dropped | Confirm shows no memo there, so a hidden one would be signed without the user seeing it |
| An address that is not valid for the asset | the recipient screen | |
| A plain address that matches several networks | a pick of the asset to send, then the rows above | |
| An Ethereum code with only an address, without a network, amount or token, as MetaMask shows it | the same as the plain address | the code names no network, so choosing Ethereum for the user could send on the wrong one |
| On a token's recipient screen, a code with only an address on that token's network, such as Tonkeeper's `ton://transfer/<address>` | the address is filled in | a wallet's receive code names its network's coin, not the token the sender picked; a code with an amount or another token is refused |
| A token the wallet has no balance for | Confirm, with the token's balance at zero so the shortfall and the ways to get it show; the token is not added to the wallet's list | the code chooses the token, not the wallet |
| A WalletConnect Pay link | a review of the merchant's request; once confirmed, it pays and reports the result back to the merchant | |
| A Solana Pay transaction request | Confirm with the merchant's name and, when the merchant sends one, its message in a Message section, like a signed message in WalletConnect; the message reads as one line of up to 280 characters | the message says what is being paid for and Solana Pay asks the wallet to show it, but it comes from the merchant, so it can't push the warnings below it off the screen or reorder its text |
| A code the app cannot read | "Not supported" | a scan never does nothing |
| A code the app can read but not open: a network without an account, a payment link that fails | why it cannot open | |

## Platform differences

None recorded.

## Rules

- Nothing is signed or sent without the confirmation screen showing the amount, recipient, network and fee, because that screen is what the user approves.

## Test codes

Scan these from another device with a test wallet; do not submit the transactions.

<details>
<summary>Payment codes and the expected result</summary>

| | |
|---|---|
| **Bitcoin amount**<br><img src="../data/payments/bitcoin-exact-amount.png" width="180" alt="Bitcoin amount QR code"><br>`bitcoin:bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4?amount=0.0001`<br>Confirm `0.0001 BTC`. | **Bitcoin address only**<br><img src="../data/payments/bitcoin-address-only.png" width="180" alt="Bitcoin address QR code"><br>`bitcoin:bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4`<br>Open the amount screen. |
| **Plain EVM address**<br><img src="../data/payments/evm-address-selection.png" width="180" alt="EVM address QR code"><br>`0x1f9090aaE28b8a3dCeaDf281B0F12828e676c326`<br>Select an asset when multiple EVM chains match, then open the amount screen. | **Ethereum USDC**<br><img src="../data/payments/ethereum-usdc.png" width="180" alt="Ethereum USDC QR code"><br>`ethereum:0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48@1/transfer?address=0x1f9090aaE28b8a3dCeaDf281B0F12828e676c326&uint256=1500000`<br>Confirm `1.5 USDC`. |
| **Solana USDC**<br><img src="../data/payments/solana-usdc.png" width="180" alt="Solana USDC QR code"><br>`solana:HA4hQMs22nCuRN7iLDBsBkboz2SnLM1WkNtzLo6xEDY5?amount=1&spl-token=EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v`<br>Confirm `1 USDC`. | **XRP destination tag**<br><img src="../data/payments/xrp-destination-tag.png" width="180" alt="XRP destination tag QR code"><br>`ripple:rEb8TK3gBgk5auZkwc6sHnwrGVJH8DuaLh?amount=10&dt=12345`<br>Confirm amount `10` with tag `12345`. |
| **Uppercase parameter keys**<br><img src="../data/payments/bitcoin-uppercase-keys.png" width="180" alt="Bitcoin uppercase parameter QR code"><br>`bitcoin:bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4?AMOUNT=0.001`<br>Confirm `0.001 BTC`; the key case is ignored. | **Bitcoin address-less URI**<br><img src="../data/payments/bitcoin-address-less.png" width="180" alt="Bitcoin address-less QR code"><br>`bitcoin:?bc=bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4&amount=0.001`<br>Confirm `0.001 BTC` from the `bc` instruction. |
| **TON comment**<br><img src="../data/payments/ton-comment.png" width="180" alt="TON comment QR code"><br>`ton://transfer/UQA5olhYULHkui4mTQM0LodWG0EqUaxmK6-e3mHrCZFO2diA?amount=1000000000&text=order+7`<br>Confirm `1 TON` with comment `order 7`. | **Excess BTC precision**<br><img src="../data/payments/bitcoin-too-precise.png" width="180" alt="Bitcoin excessive precision QR code"><br>`bitcoin:bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4?amount=0.000000001`<br>Do not round; the amount is dropped and entered on the amount screen. |
| **TON USDT**<br><img src="../data/payments/ton-usdt.png" width="180" alt="TON USDT QR code"><br>`ton://transfer/UQA5olhYULHkui4mTQM0LodWG0EqUaxmK6-e3mHrCZFO2diA?jetton=EQCxE6mUtQJKFnGfaROTKOt1lZbDiiX1kCixRv7Nw2Id_sDs&amount=1000000&text=order+7`<br>Confirm `1 USDT`; the amount is in the token's units. | |

**Partially specified payments** open the recipient screen when a required memo is missing or the address does not fit the asset, the amount screen otherwise.

| | |
|---|---|
| **XRP without destination tag**<br><img src="../data/payments/xrp-amount-only.png" width="180" alt="XRP amount-only QR code"><br>`ripple:rEb8TK3gBgk5auZkwc6sHnwrGVJH8DuaLh?amount=10`<br>Amount `10` is preserved; add a destination tag only if required. | **XRP without amount**<br><img src="../data/payments/xrp-tag-only.png" width="180" alt="XRP destination-tag-only QR code"><br>`ripple:rEb8TK3gBgk5auZkwc6sHnwrGVJH8DuaLh?dt=12345`<br>Tag `12345` is preserved; enter the amount. |

**Scanner rendering**: a code must be read however it is drawn, from the camera and from a picked image alike.

| | |
|---|---|
| **Light on dark**<br><img src="../data/payments/bitcoin-address-only-inverted.png" width="180" alt="Inverted Bitcoin address QR code"><br>`bitcoin:bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4`<br>WalletConnect and dark-mode screenshots draw the code this way; open the amount screen. | |

</details>
