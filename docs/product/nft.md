# NFT

See the wallet's NFTs by collection, open one, send it, save its image, use it as the wallet avatar, or report it.

```mermaid
flowchart LR
    A[Collections] --> B[Collection] --> C[NFT] --> D[Send, Save to Photos, Set as Avatar, Report]
    A --> E[Unverified] --> B
```

1. NFTs load once when a wallet is imported, when Collections opens or is pulled, and when an NFT arrives or leaves; [Refresh](wallet.md#refresh) lists every moment. The wallet screen shows a Collections preview, and Collections lists every verified collection with its count.
2. A collection shows its NFTs in a grid; an NFT shows its image, name, collection, Properties, description, links, and its contract and token ID.
3. From an NFT the user can Send it, "Save to Photos", "Set as Avatar" for the current wallet, or Report it (Spam, Malicious, Inappropriate Content, Copyright, Other).

## Expected results

| When | Expected | Why |
|---|---|---|
| A collection is not verified | it is gathered under the "Unverified" row | spam never mixes with the wallet's real NFTs |
| An NFT belongs to no collection, on Solana or TON | it is its own collection, named after the NFT, under "Unverified" | a standalone NFT is still the user's, but most of them are airdropped spam |
| The user opens Receive for an NFT | it asks which network first; each network shows its own logo, never the coin it pays fees in | Arc pays fees in USDC, but the user is choosing a network, as on Import Wallet |
| The user comes back to Collections from a collection or an NFT | it does not refresh again; a pull still does | an offline user sees one failed-refresh toast, not one per return |
| The user pulls Collections again within 5 minutes | the same list, unless one of the wallet's NFT transfers was recorded since | NFT lookups are slow and rarely change |
| A refresh fails | the list stays on screen, an Unverified row alone included, and a toast says so | |
| A refresh fails and there is nothing to show | the error takes the list's place | |
| The wallet has no NFTs | "Your NFTs will appear here. Receive your first NFT" | |
| An NFT is sent on a network that uses a memo, Solana or TON | Confirm shows the memo row, as for a coin or token | the memo typed or scanned on the recipient screen is signed with the transfer, so the user sees it before signing |
| An NFT the wallet no longer holds is opened from a transaction | it is fetched; the screen keeps a way back while it loads and shows the error if the fetch fails | a sent or burned NFT is not stored on the device |

## Toasts

Toasts follow the shared [Toasts](../PRODUCT.md#toasts) section.

| When | Toast | Shows on |
|---|---|---|
| An NFT is saved to Photos | ✅ Save to Photos | the NFT |
| An NFT is set as the wallet's avatar | ✅ Set as Avatar | the NFT |
| An NFT is refreshed | ✅ Refresh | the NFT |
| An NFT is reported | ✅ Successful | the NFT |
| Saving, refreshing or setting the avatar fails | ❌ the reason | the NFT |
| Refreshing collections fails | ❌ the reason | NFT collections |

## Platform differences

| When | iOS | Android | Expected |
|---|---|---|---|
| The user opens an NFT's actions | "Save to Photos" is offered | "Save to Photos" is offered from Android 10 | Intentional: from Android 10, saving to the gallery needs no storage permission |
