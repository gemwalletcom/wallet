# Wallet

The home screen and the wallets themselves: what the selected wallet holds and is worth, the way into every action, and switching, pinning and managing wallets.

## Wallet screen

```mermaid
flowchart LR
    A[Wallet opens from what is stored] --> B[Name, total, actions, asset rows, banner]
    B --> C[Prices arrive live]
    B --> D[Pull to refresh] --> E[Balances and new tokens]
    B --> F[Search] --> G[Assets, perpetuals and NFTs, grouped] --> H[Add a missing asset]
    B --> I[Tap an asset] --> J[Asset screen]
```

1. The screen opens instantly with what the app already knows: wallet name, total with its 24h change, the action buttons, the asset rows with balance, price and value, and any banner.
2. Pinned assets come first, then the rest by value.
3. Send, Receive and Buy show for every wallet that can sign, and Swap where a swap is possible.
4. Pull-to-refresh updates the screen in place; [Refresh](#refresh) says what each refresh loads.
5. One search covers assets, perpetuals and NFTs, grouped, and an asset the wallet does not have can be added from the result.

| When | Expected | Why |
|---|---|---|
| Several banners apply | the wallet and asset screens show at most one, the most important; closing it brings up the next | |
| The wallet's key no longer has full control of a network account | a non-dismissible warning; actions for the affected account are unavailable | the wallet must refuse transactions it cannot authorize |
| An imported wallet becomes the current wallet | its accounts are checked for full control once; a failed check is retried each time the wallet becomes current, until one succeeds; a created wallet is never checked | a created wallet's key is new, so no one else controls its accounts; the server keeps an account it found controlled by another key for a year, and looks up a fully controlled account again on every check |
| The wallet is watch-only | a notice instead of buttons, on the wallet and asset screens and in an empty transaction list; a link to receive, buy, sell or swap opens nothing and a payment link says it is not supported; no account-control warning | it holds no key that could lose control |
| The asset is a native coin | it is titled by its network | |
| The wallet has no address on a network | none of that network's assets are listed | a network without an address has nothing to send, receive or refresh |
| The user hides balances | one switch hides them everywhere | |
| Prices change | they arrive live, with no timer | |
| The user switches wallet | the screen is rebuilt for the new wallet | |
| Search matches an NFT in an unverified collection | it is not listed; it stays under Collections' "Unverified" row | spam never mixes with the wallet's real NFTs |
| Search finds more assets than its preview shows | the Assets header opens the full list, also when some of the found assets are pinned | pinned rows share the fetched window, so they count toward more |

Asset logos and charts follow the shared [Asset logos](../PRODUCT.md#asset-logos) and [Charts](../PRODUCT.md#charts) sections.

## Refresh

```mermaid
flowchart TD
    A[Import] --> F{First load done?}
    B[App launch] --> F
    C[Wallet switch] --> F
    F -- not yet --> G[Transactions and NFTs, once per wallet]
    A --> R[Balances and new tokens, every time]
    B --> R
    C --> R
    D[Pull to refresh on the wallet screen] --> R
    H[Collections opens or is pulled] --> N[NFTs]
    I[An NFT arrives or leaves] --> N
    J[Activity opens, is pulled or stays open] --> T[Transactions]
    K[A transaction arrives] --> T
```

What each moment loads:

| Moment | Balances | New tokens | Transactions | NFTs |
|---|---|---|---|---|
| A wallet is imported | yes | yes | yes, the first load | yes, the first load |
| A wallet is created | no | no | no | no |
| The app launches | yes | yes | only if the first load is not done | only if the first load is not done |
| The user switches wallet | yes | yes | only if the first load is not done | only if the first load is not done |
| The user pulls to refresh the wallet screen | yes | yes | only if the first load is not done | no |
| The wallet screen opens, or the app returns from the background | no | no | no | no |
| Activity opens, is pulled or stays open | no | no | yes | no |
| Collections opens or is pulled | no | no | no | yes |
| A transaction arrives | the assets it moved | no | yes | only if it moved an NFT |
| The user's own NFT transfer completes | the assets it moved | no | no | yes |

1. Everything a moment loads starts at the same time as separate requests, without waiting for the wallet screen or the unlock.
2. A wallet's first load brings in its transactions and NFTs once. After that Activity and Collections load their own, and a change on the network brings in what it touched.

| When | Expected | Why |
|---|---|---|
| A wallet has never loaded | a "Loading" row shows until its tokens have loaded | |
| NFTs answer after the rest of the first load | the loading row and the pull-to-refresh spinner end without them, and the Collections preview appears when they arrive | a slow NFT lookup never holds back balances, tokens or transactions |
| The first NFT load is done | launching, switching wallet and pulling the wallet screen never load NFTs again | an NFT that arrives or leaves brings the list up to date on its own |
| The first NFT load fails | it is tried again at the next launch or wallet switch, or when Collections opens | a first load counts only once it succeeds |
| The first transactions load fails | it is tried again at the next launch, wallet switch or pull, or when Activity opens | a first load counts only once it succeeds |
| A created wallet is refreshed for the second time | balances and new tokens load as for any wallet; its transactions and NFTs count as already loaded | a wallet created a moment ago has no history |
| Something changed while the app was closed | the change arrives when the app reconnects, for up to 7 days; after that the Collections preview is current again once Collections opens | |
| The wallet's networks have no NFTs, such as a Bitcoin wallet | NFTs are never loaded and Collections does not show | |

## Balances

```mermaid
sequenceDiagram
    participant Screen as Wallet screen
    participant App
    participant Chain as Each network
    Screen->>App: refresh
    par every network at once
        par coin
            App->>Chain: coin balance
            App-->>Screen: the coin balance updates as soon as it answers
        and staking
            App->>Chain: staking balance
            App-->>Screen: the staked balance updates as soon as it answers
        and tokens
            App->>Chain: token balances
            App-->>Screen: the token rows update as soon as they answer
        and earn
            App->>Chain: earn balances
            App-->>Screen: the earn balance updates as soon as it answers
        end
    end
```

1. A refresh asks every network at the same time; on each network the coin, staking, token and earn balances are separate requests.
2. Each balance updates its row as soon as its own request answers, without waiting for the other requests of that network.

| When | Expected | Why |
|---|---|---|
| Networks answer at different speeds | the fastest network shows first | the fastest answer is never held back by the slowest |
| Staking answers after the coin | the coin balance shows first, then the staked balance | a slow request never holds back the others |
| A row did not change | it is not touched | |
| One balance request fails | the other balances of that network still update | a failing request holds nothing back |
| A network or balance fails or does not answer | it keeps its last values on screen; there is no "unknown" state | |

## Wallets

Switch between wallets, pin the ones used most, and manage a wallet: name, avatar, its Secret Phrase or Private Key, and delete.

```mermaid
flowchart LR
    A[Wallet] --> B[Show Secret Phrase] --> C[Authenticate] --> D[Security reminders] --> E[Words shown]
    A --> K[Show Private Key] --> L[Security reminders] --> M[Select account] --> N[Authenticate] --> O[Key shown]
    A --> F[Delete] --> G[Confirm] --> H[Authenticate] --> I[Removed] --> J[Next wallet selected]
```

1. Wallets lists "Create a New Wallet", "Import an Existing Wallet", then every wallet with its avatar, name and "Multi-Coin" or its address; the current one has a checkmark.
2. Tapping another wallet selects it; a long press pins it into a "Pinned" section above the rest.
3. A wallet's screen edits the name and sets an avatar from an emoji or one of its own NFTs.
4. A wallet's screen has a Backup section with "Show Secret Phrase", or "Show Private Key" for a wallet imported from a key, and for a Secret Phrase wallet an Advanced section with "Show Private Key" for one of its accounts.
5. "Show Private Key" under Advanced opens the security reminders, then the account list, then the key with a Copy button.
6. Delete removes everything the wallet owned on the device.

| When | Expected | Why |
|---|---|---|
| Wallets are listed | Multi-Coin first, then single-network, then watch-only | |
| "Show Private Key" opens under Advanced | the same security reminders, worded for one exported account key | the Secret Phrase still backs it up, so losing the key loses nothing; theft is the risk |
| The account list shows | each account's network and short address, in the same network order on both apps, under a neutral note that the Secret Phrase already backs these accounts up | |
| The wallet has one exportable account | the account list is skipped | |
| Any wallet picker opens (WalletConnect, Rewards) | the same Pinned section | |
| The user edits the name | it is saved as typed; a blank name keeps the last one | |
| The wallet has a single network | its screen shows the address with an explorer link | |
| The wallet is watch-only | no "Show Secret Phrase" or "Show Private Key" row | |
| A Secret Phrase wallet lists accounts for a private key | only networks whose raw key another wallet can import; no Bitcoin-family or Cardano account, EVM networks one row each | a Bitcoin key would be raw, not WIF, and Cardano has no raw-key import |
| A NEAR private key is exported | `ed25519:` followed by base58 of the 64-byte keypair (seed followed by public key) | uses the NEAR key format |
| A Solana private key is exported | base58 of the 64-byte keypair (seed followed by public key), for both Secret Phrase and imported-key wallets | other wallets can import the same account |
| A Sui, Aptos or Stellar private key is exported | Sui as `suiprivkey1…` (SIP-15), Aptos as `ed25519-priv-0x…` (AIP-80), Stellar as the `S…` secret seed | the network's own key format imports into its other wallets and cannot be mistaken for an address |
| A private key is shown | its warning names the key, not the Secret Phrase | |
| The wallet holds another account on a network sharing the key's derivation path | the warning adds that the key also controls the wallet's accounts on those networks, named EVM for the EVM family and listed by network name otherwise | one key unlocks every network that shares its derivation path |
| A single-network wallet's private key is shown | no warning about other accounts | a single-network wallet has no other account to warn about |
| A wallet imported from a private key shows its key | the security reminders and the warning above the key name the private key, never the Secret Phrase | the phrase wording on a key screen misled users (#1394) |
| A wallet is deleted | the app switches to the next wallet: Multi-Coin first, then the oldest | |
| The last wallet is deleted | the app returns to onboarding | |
| A wallet that trades perpetuals is deleted | the Hyperliquid key that signed its orders leaves the device with it, unless another wallet on the device has the same address | the key keeps trading the account until its approval expires |
| The Hyperliquid key of a deleted wallet cannot be removed | the wallet and its Secret Phrase or private key are still deleted | the secret leaving the device matters more than a trading key whose approval expires |
| A network is retired | it is no longer offered anywhere | the network no longer works |
| A network is retired, for a Multi-Coin wallet | the wallet loses that network's account and everything stored for it | |
| A network is retired, for a watch-only wallet on it | the wallet is removed | |
| A network is retired, for a single-network or private key wallet on it | the wallet stays with its address, so its Secret Phrase or private key can still be shown | deleting a wallet that holds a key could lose that key for good |

Showing and copying a Secret Phrase or private key follow the shared [Secrets](../PRODUCT.md#secrets) section.

## Toasts

Toasts follow the shared [Toasts](../PRODUCT.md#toasts) section.

| When | Toast | Shows on |
|---|---|---|
| An asset is pinned | 📌 Pinned: Bitcoin | the wallet or search |
| An asset is unpinned | 📌 Unpinned: Bitcoin | the wallet or search |
| A token is added from search or a network's assets | ➕ Added to wallet | where it was added |
| A token is added but its balance cannot load | ❌ the reason | where it was added |

## Platform differences

| When | iOS | Android | Expected |
|---|---|---|---|
| The user finishes a search | no extra sync | syncs the balances of the assets the search found | Intentional: a one-sided feature, added to iOS only when required |

## Rules

- Coin, staking, token and earn balances are separate requests, never merged into one, because one slow or failing request must not hold back the others.
- An answer always belongs to the wallet it was requested for, never the wallet on screen.
- Prices are kept in USD and converted once to the chosen currency, so every screen shows the same value.
- While any wallet exists the app always has a selected wallet.
