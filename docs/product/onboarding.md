# Onboarding

Getting a wallet into the app: create a new one, or import one with a Secret Phrase, a private key or an address.

## Create wallet

```mermaid
flowchart LR
    A[Accept Terms] --> B[Security reminder] --> C[Secret Phrase] --> D[Secret Phrase verification] --> E[Wallet created] --> F[Wallet screen]
```

1. The user accepts the terms and reads the security reminder.
2. The user sees a new 24-word Secret Phrase, 12 words to a page in two numbered columns, with dots and "12/24 words" under them, and can copy all of it from either page with Copy, which sits above the main button. On the first page the button reads Next and opens the second page; on the second it reads Continue and opens "Confirm".
3. The user verifies it on the "Confirm" screen. Six numbered places are asked in order, one from every four words of the phrase, and the six words around the next place show shuffled on buttons, three to a row. Tapping the right word fills its place.
4. The wallet is created, named "Wallet #N", selected, and the wallet screen opens.

| When | Expected | Why |
|---|---|---|
| The terms were already accepted on this install | they are not asked again; the security reminder still shows on every create | |
| The user accepts the terms | the next screen opens once; whether the terms are asked is decided when create or import opens, not while it is open | accepting must not also replace the screen underneath |
| The user is on the first page of the Secret Phrase | the button reads Next and opens the second page; it reads Continue, and opens "Confirm", only on the last page | every word has been on screen before the check, and Continue on the first page read as if 12 words were the whole phrase |
| "Confirm" opens | one place is picked at random from words 1 to 4, one from 5 to 8, and so on, a new pick each time the screen opens | tapping all 24 back proved no more than six, and one place from every four covers the whole phrase without being predictable |
| A place is asked on "Confirm" | the six words nearest to it in the phrase are offered, in a new order each time | neighbouring words test the order of the phrase, which only the written copy gives, and six make a blind first tap less likely than four |
| The user taps a word that does not belong in the outlined place on "Confirm" | the word shakes, turns red for a moment and plays the error [haptic](../PRODUCT.md#haptics); nothing is filled in | a tap that did nothing read as slow or broken |
| The six offered words hold the same word twice | either of its two buttons fills the place | the two words are the same, so neither tap is wrong |

## Import wallet

```mermaid
flowchart LR
    A[Import Wallet] --> B[Multi-Coin or a network] --> C[Secret Phrase, private key or address] --> D{Already in the app?}
    D -- yes --> E["Already imported" sheet] -- Continue --> H[Opens the existing wallet]
    D -- no --> F[Wallet imported] --> G[Wallet screen]
```

1. The user taps Import Wallet and picks Multi-Coin or a network.
2. The user types, pastes or scans a Secret Phrase, a private key or an address, and taps Import.
3. The wallet is imported, named and selected in one step, and the wallet screen opens.

The Import screen, top to bottom:

| Part | Multi-Coin | A single network |
|---|---|---|
| Title | Multi-Coin | the network, such as Ethereum |
| Picker | none | Phrase, Private Key where the network supports one, and Address |
| Input | the Secret Phrase | the picked kind |
| Buttons under the input | Paste | Paste and Scan, side by side |
| Note under the input | none | with Address, the view-only warning |
| Main button | Import | Import |

| When | Expected | Why |
|---|---|---|
| The user picks Multi-Coin | it takes a Secret Phrase | |
| The user picks a single network | it takes a Secret Phrase, a private key where the network supports one, or an address for a watch-only wallet | |
| The user taps Paste | the copied text fills the input; a pasted Secret Phrase or private key is then cleared from the clipboard | a secret must not stay on the clipboard |
| A private key is entered for Sui or Aptos | Sui takes `suiprivkey1…` (SIP-15) and Aptos `ed25519-priv-0x…` (AIP-80), and both still take bare hex | bare hex is what the app and older wallets exported before the standard formats |
| A private key is entered for Solana or NEAR | Solana takes the base58 64-byte keypair or hex, NEAR `ed25519:` with the base58 64-byte keypair; a Solana address, a NEAR public key and a NEAR implicit account are refused as an invalid private key | an address read as a key makes a wallet at another address whose key is public, and anyone can take funds sent there |
| The user taps Paste with nothing on the clipboard | the input stays as it is | there is nothing to paste over what was typed |
| The user taps Scan | the scanner opens for the picked kind, and the scanned code fills the input | |
| The user types a Secret Phrase | word suggestions complete the last word, and a tap replaces it | |
| The cursor is inside the phrase | no suggestions show | a tap never changes the wrong word |
| An address is typed as a name | the resolved name becomes the wallet name | |
| The wallet already exists | the "already imported" sheet shows; Continue opens that wallet, and closing the sheet leaves the import screen and the current wallet as they were | the user decides whether to switch; the import must not switch wallets behind a sheet the user dismissed |
| The wallet already exists and the app lock offer is due | the "already imported" sheet closes, then the offer opens | the offer must not open behind the sheet |
| An import fails | its error shows in an alert after every failed attempt | a retry with the same mistake must not look like nothing happened |
| A Secret Phrase has words outside the word list | those words turn red in the input until it changes | the user sees which word to fix without matching the list to the phrase |
| The system closes the app after the first wallet and the user returns | the screen the user left opens | |

Names follow the shared [Names](../PRODUCT.md#names) section.

## App lock offer

```mermaid
flowchart LR
    A[Wallet created or imported] --> B{Offered before, already on, or unavailable?}
    B -- no --> C[Enable Face ID or Passcode, or Skip] --> D[Wallet screen]
    B -- yes --> D
```

| When | Expected | Why |
|---|---|---|
| A wallet is created or imported, the device has biometrics or a passcode, and app authentication is off | before the wallet screen, the app offers to turn it on with Enable and Skip | a new wallet should not stay open to anyone holding the unlocked phone |
| The offer opens | it is titled with the device's unlock method, Face ID, Touch ID, Optic ID or Passcode, with that method's symbol and Enable with its name | the user sees the exact unlock they are turning on |
| The user taps Enable | the device asks for authentication, then app authentication is on as if turned on in Settings → Security | |
| The authentication prompt is cancelled or fails | the offer stays open | |
| The user taps Skip or goes back | the wallet screen opens | Settings → Security still turns it on |
| The offer was shown once on this install | it is not shown again, whatever was chosen | |
| The phone rotates, or the theme or language changes, while the offer is open | the offer stays open over the wallet | the wallet is already created; going back to the welcome screen would offer to create it again |
| App authentication is already on, or the device has no biometrics or passcode | no offer | |

## After create and import

```mermaid
flowchart TD
    A[Wallet screen opens] --> B{Created here?}
    B -- yes --> C[Default assets at zero, live prices, welcome banner]
    B -- no --> D[Fetch balances]
    B -- no --> E[Discover tokens]
    B -- no --> F[Load transactions]
    B -- no --> G[Load NFTs]
    D --> H[List updates]
    E --> H
    F --> H
    G --> H
```

| When | Expected | Why |
|---|---|---|
| The wallet was created | its default assets, live prices and the welcome banner with Buy and Receive; nothing is fetched until its second refresh | a created wallet has no history |
| The wallet was imported | it fetches its balances, discovers its tokens, and loads its transactions and NFTs, four separate requests at the same time | |
| An imported wallet's token discovery has not completed | a "Loading" row stays above the list | |

## Platform differences

| When | iOS | Android | Expected |
|---|---|---|---|
| A Secret Phrase has words outside the word list | from iOS 26 they turn red in the input; before, only the alert names them | they turn red in the input | Intentional: SwiftUI colors part of an editable text only from iOS 26 |
| The app lock offer opens on a device with biometrics | Face ID, Touch ID or Optic ID, with that symbol | Passcode, with a lock | Intentional: Android has no single name for its unlock methods, and its Security settings already call it Passcode |

## Rules

- The Secret Phrase never leaves the device and is never written to a log.
- Showing and copying a Secret Phrase or private key follow the shared [Secrets](../PRODUCT.md#secrets) section.
