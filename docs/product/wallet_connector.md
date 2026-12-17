# WalletConnect

Connect the wallet to a dapp by scanning or pasting its code, then approve or reject what the dapp asks to sign: a message or a transaction. A switch to another network follows the dapp without a review.

```mermaid
flowchart LR
    A[Scan or paste code] --> B[Connection proposal: app, verification, wallet, permissions] --> C{Approve?}
    C -- yes --> D[Connected, listed in Settings]
    C -- no --> E[Rejected, nothing connected]
    D --> F[Request from the dapp] --> G{Still valid?}
    G -- expired --> H[Request expired, refused]
    G -- yes --> I[Review: app, wallet, network, what is signed] --> J{Approve?}
    J -- yes --> K[Authenticate, signed, sent back to the dapp]
    J -- no --> L[Rejected, dapp told]
    D --> M[Disconnect]
```

1. The user scans or pastes a WalletConnect code; the proposal shows the app, its verification level, the wallet it will connect and the permissions ("View your balance and activity", "Send approval requests").
2. Approve connects the wallet; the connection appears under WalletConnect in Settings with the app, the wallet and the networks, and can be disconnected there.
3. A request from a connected dapp opens a review: the app, the wallet, the network, and the message or transaction to sign, with the same fee and simulation warnings as any transfer.
4. Approve signs it with the device's authentication and returns the result to the dapp.

## Expected results

| When | Expected | Why |
|---|---|---|
| The dapp fails verification | the proposal or one-click sign-in shows it before the user connects | |
| A dapp on the same phone opened Gem to connect, sign in or answer a request | once the user approves or rejects, Gem goes back to the dapp: to the app or page the dapp names, otherwise to the app that opened Gem | the user started in the dapp and finishes there; a code scanned from another device stays in Gem |
| A dapp on the same phone opened Gem with several requests waiting | Gem goes back once the last of them is answered | going back after the first would leave the others unanswered |
| A request Gem fails to answer, such as a signature that failed | Gem stays open and shows why | the user needs to read the failure |
| Gem refuses a connection or sign-in itself, such as a site flagged as malicious or not the app it names, networks it does not support or no wallet for them | Gem stays open and shows why, even when a dapp on the same phone opened it | the user needs to read the refusal; going back would hide it |
| A dapp requires a network Gem does not connect, such as Cosmos, Algorand or a test network, or offers only such networks | Gem refuses before showing the proposal with "This connection requires a network that isn't supported." | approving could not connect them, so the proposal would end in an error after Connect; the user has a wallet, so "No supported wallets" would mislead |
| A dapp names a page outside its own site, a page on gemwallet.com, a Gem, WalletConnect or system link (phone, messages, mail, App Store, settings), or a non-https page to go back to | Gem does not open it and goes back to the app that opened Gem instead | a dapp must not steer the user into Gem's own screens, another site, another app's action or an insecure page |
| The user answers more than 10 minutes after the dapp opened Gem | Gem stays open | the user has moved on and does not expect to be sent to the dapp |
| A dapp opens Gem's WalletConnect link with nothing in it | Gem opens without an error and shows the dapp's request when it arrives | dapps bring the user back to answer with that link |
| A request to sign comes for a wallet that is not the current one | that wallet becomes current before the request shows, the wallet's screens return to its main screen, and it stays current after the user signs or rejects | the request, its fee and any Buy, Swap or Receive it offers all belong to the connected wallet |
| The user rejects a request | a refusal goes back to the dapp | |
| The user cancels Face ID, Touch ID or the passcode after Confirm on a request or a sign-in | the review stays open with no error and the dapp is not answered; Confirm asks again and the close button refuses the request | as at Confirm on a transfer: a mistaken tap or a failed Face ID should not end the dapp's request, and rejecting stays one tap away |
| A new request arrives while another one is on screen | the new request shows and the earlier one is refused, so its dapp is told | the earlier review is gone and can no longer be approved |
| A new request arrives while an approved request or connection is still being sent | the answer still reaches its dapp | the user already approved it |
| A request, connection or sign-in is rejected while its approval is still being prepared | the dapp gets one answer, the first one finished | a dapp told both could act on either |
| The same connection code is opened again while its proposal is on screen | the proposal stays; approving or rejecting it closes it | a code opened again while its proposal is shown is subscribed to once and leaves that proposal as it is |
| A second connection is approved before the first dapp confirms its own | each connection is listed under, and signs with, the wallet it was approved with | a request is reviewed and signed by its connection's wallet (`the connection is listed under the wallet that approved it`) |
| The app is opened with a dapp already connected and a new dapp's code arrives at once | the new proposal shows and can be approved | the client is set up once, so the proposal arrives once and no copy of it is refused, which the dapp would see as a failed connection |
| A request has expired | "Request expired"; it cannot be approved and is never signed | |
| A request names no expiry | it expires 15 minutes after it arrives | WalletConnect's own dapp library stops waiting for an answer after 15 minutes, so a request sent days ago must not show when the app next opens |
| A request expires while its review is open, including while the review offers Buy or Receive | the review closes within a few seconds with "Request expired" and nothing is signed | the dapp has stopped waiting; a send it never hears about invites the user to pay twice |
| A dapp sends a transaction Gem can't read or sign as it is, such as one missing a field | the review shows "This request is invalid and can't be completed." and nothing is signed | technical text means nothing to someone deciding whether to sign |
| A message to sign comes from a site flagged as malicious | it is refused before anything is signed | a message to sign is checked like a transaction |
| A connected site is flagged as malicious after it connected | its next request is refused before anything is signed | each request is checked against its own Verify attestation, not only the one from connecting |
| A dapp disconnects, or the user disconnects it, while its request is on screen | the review closes and nothing is signed | the dapp no longer listens for the answer |
| A permit to sign names a flagged spender | a critical warning on the review | |
| A message to sign has a value its type does not allow, such as letters in a number, a number too big for its size or a list of the wrong length | it is refused before the review and the dapp is told | it could never be signed, and the review shows only what will be signed |
| A permit to sign has an amount or deadline that is not typed as a number, or lets a spender take several tokens at once | the review still warns about the approval, as unlimited when the amount isn't a number | a drainer shouldn't escape the warning by writing its permit differently |
| A message to sign shows a summary, such as a permit's spender, token and amount | the summary always leads to the full message: through Details when it has more rows, otherwise View full message opens it directly | a summary leaves fields out; the user can read everything they sign |
| A transaction names a sender other than the session's account, on an EVM network, Tron or Sui | it is refused before anything is signed | the review reads as a send from the session's account |
| A Solana or Sui request names an account next to its transaction | the review still shows the balance changes of the session's account | the dapp must not choose whose gains and losses the user is shown |
| A transaction on an EVM network names its own gas limit | the fee shown, the balance check and the signature all use the dapp's gas limit; with no limit, or an empty or zero one, they use Gem's estimate | the user approves the fee that is signed, as in other wallets |
| An approved transaction fails to send | the dapp is never told it was sent | a failed send must not reach the dapp as a transaction hash |
| A dapp asks to sign in with one click | one review shows the app, its verification level, the wallet to sign in with, the network and the Sign-In message; Confirm signs it and connects that wallet | the dapp connects and signs in with one approval instead of two |
| A one-click sign-in names a different site than the app asking, or names its site as anything but a host with an optional port | it is refused and the app is told so | the signed message opens with that name exactly as the dapp wrote it, and the signature would log the user in to the site it reads as |
| A message to sign opens as a sign-in to a site but names a different site than the app asking, or is not a complete sign-in message | it is refused before anything is signed | a site that reads it loosely would still accept the signature as a login |
| A one-click sign-in is approved while another dapp connects with another wallet | each connection is listed under, and signs with, the wallet it was approved with | a sign-in keeps only the connections of the wallet that signed in |
| A Solana or Sui transaction changes who controls the account | "Account control change" on the review, and Confirm is off | who controls the account is the user's choice in the wallet, not a dapp's |
| A transaction approves a token: an approval, an allowance increase or a Permit2 approval | the review shows a token approval with the token, spender and amount; a flagged spender or token stops Confirm | the spender is who can move the token afterwards |
| A Solana transaction leaves another address able to spend a token of the wallet, whichever program grants it | the review shows the token, the spender and the amount, and warns when the amount is unlimited or the spender is a plain wallet; an approval used up or revoked in the same transaction is not shown | nothing moves when it is signed, so the balance changes alone would show only the fee |
| Gem can't confirm what a Solana transaction does, because its simulation fails or the node doesn't answer | a transaction that itself approves a token or changes an authority shows "Account control change" and Confirm is off; any other stays confirmable | a dapp can make the simulation fail on purpose to hide what is handed over |
| A Solana transaction lets another address close a wrapped SOL account of the wallet | "Account control change" on the review, and Confirm is off | closing the account pays out all the SOL in it |
| A Solana transaction takes stake out of the wallet's control, by a new withdraw authority, a withdrawal, a split or a merge | the stake counts as SOL leaving the wallet; stake withdrawn to the wallet shows as SOL received | the stake is the user's SOL even though it sits in another account |
| A token approval or permit names a plain wallet as its spender, on an EVM network or Tron | the review warns that the spender is a wallet, not a contract, in place of the approval warning; a limited approval to a contract that lasts more than 30 days also warns that it lasts too long | dapps approve contracts; an approval to a wallet is how approval scams take tokens |
| A request's review opens while its network fee is still loading | the head already shows what the request approves or sends, such as "Unlimited USDT", when the wallet knows that token; a token it does not know yet keeps only its icon until the load ends | the amount is what the user decides on, and the fee can take seconds; a guessed symbol or amount would mislead |
| A contract, spender or recipient on the review has a known name, such as USDC | the name with the short address beside it on one line, as on Send | a name the user did not give could imitate another address |
| A transaction sends a token to an address flagged as malicious, by a transfer or by spending an earlier allowance, on an EVM network or Tron | it is refused before anything is signed, as on Send | a dapp must not route a send around the check the Send screen makes |
| A transaction that reads as a token transfer or a collection approval also sends coins to the contract it calls | the contract is the address checked, and a flagged one is refused before anything is signed | the coins go to the contract, whatever recipient its call data names |
| A token approval or permit is for 2^128 base units or more, not only the exact maximum, on an EVM network or Tron | the review shows it as unlimited, with the unlimited approval warning | no real token supply comes near that amount, and a drainer shouldn't escape the warning by asking for one unit less than the maximum |
| A transaction approves a token and also sends coins | the review shows a contract call headed by the coins it sends, not the approval, with the predicted balance changes | the review shows everything that leaves the wallet, even when the balance trace fails |
| A transaction on Solana, TRON or TON sends the network's coin from the wallet | the review is headed by the amount it sends, and the balance must cover that amount plus the fee | the review shows everything that leaves the wallet, even without a simulation |
| A dapp asks to sign several Solana transactions at once | each transaction shows its own review in turn; rejecting any one refuses them all, and the dapp gets the signed transactions only once every one is signed | the user sees everything they sign, and a dapp never gets part of a batch it needs whole |
| A batch holds a transaction Gem can't read | it is refused before any review shows | the user is never asked to sign part of a batch that can't finish |
| A dapp asks to sign or send a transaction that sends coins to one address: a native send on an EVM network or Solana | the review shows the recipient, whether Gem sends the transaction or only signs it | the user sees where the coins go before anything is signed |
| A TRON call also sends a TRC-10 token | a warning on the review names the token and amount, and Confirm stays open | the review shows everything that leaves the wallet, and dapps built on TRC-10 keep working |
| A TRON request stakes, unstakes, votes, withdraws, or delegates or reclaims energy or bandwidth | the review shows the action and the TRX amount, plus the receiver, validators and resource it names, and the lock time when a delegation is locked; Confirm stays open | the review shows everything that leaves the wallet, and energy-rental dapps send delegations legitimately |
| An approval or permit names a spender that is a wallet rather than a contract, including a wallet running delegated EIP-7702 code | a warning on the review | approving a wallet is how drainers take tokens, and a delegated wallet is still moved by whoever holds its key |
| A dapp asks to switch to a network Gem supports where the wallet has an account | the network joins the connection and the dapp switches, with no review | the address is the same on every Ethereum-style network, so nothing new is shared |
| A dapp asks to switch to a network Gem does not support | the dapp is told the network is unknown; nothing shows | |
| A dapp connected only on non-Ethereum networks asks to switch | the dapp is told the network is unknown | it was never given the Ethereum address |
| A WalletConnect Pay link | a payment review instead of a connection (see [Transfer](transfer.md)) | |
| A WalletConnect Pay verification page is over https on the payment's own host | it loads | |
| A WalletConnect Pay verification page is anywhere else | it opens in the browser | |
| The verification page reports a failure | it closes and the user sees an error instead of waiting on it | |

## Toasts

Toasts follow the shared [Toasts](../PRODUCT.md#toasts) section.

| When | Toast | Shows on |
|---|---|---|
| A WalletConnect link is scanned, pasted or opened | 🌐 WalletConnect... | any screen, until the connection sheet opens |
| A payment link is being prepared | 🌐 Loading | any screen, until the payment opens |
| An answer goes back to a dapp Gem cannot open itself, on iOS | ✅ Return to the dapp's name | where the user lands after answering |
| A payment's gateway reports a problem after paying | ❌ the gateway's message | where the user lands after Confirm |
| A payment's verification fails | ❌ An error occurred! | where the user lands |
| A verified payment cannot be prepared | ❌ the reason | Payment verification |

## Platform differences

| When | iOS | Android | Expected |
|---|---|---|---|
| An answer goes back to a dapp that names no app or page of its own | a toast tells the user to return to the dapp | Gem moves to the background and the app that opened it shows | Intentional: iOS lets no app go back to the app that opened it |

## Rules

- A request is signed only from its review screen.
