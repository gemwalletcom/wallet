# Settings

Reach the wallets, protect the app, tune currency, language and appearance, choose networks, read about the app, and turn on developer tools.

1. Settings lists Wallets, Security, Notifications, Preferences, WalletConnect, Support, Rewards, About Us and, once turned on, Developer.
2. Preferences: Currency (a searchable list with "Recommended" above "All"), Language, Appearance (System, Light, Dark), Networks, Contacts, and the Perpetuals switch with its default leverage, take profit and stop loss.
3. Security: "Enable Face ID" (or Touch ID, or "Enable Passcode"), then "Require authentication" after Immediately, 1 minute, 5, 15, 1 hour or 6 hours, and Hide Balance.
4. Networks: a Status row with the API, the Stream and each Gem Wallet Node with its latency; per network, the node in use (Gem Wallet Node per region, or one the user added) and the block explorer.
5. Notifications holds one switch for push and a link to Price Alerts; pushes cover the wallet's transactions, its Price Alerts and support replies.
6. About Us: Terms of Services, Privacy Policy, Visit Website, Community links and Version.

```mermaid
flowchart LR
    A[Gem opens] --> C[Covered until Face ID, Touch ID or passcode]
    B[Gem returns from the background] --> D{Lock period passed?}
    D -- no --> E[Gem as it was]
    D -- yes --> C
    C -- success --> E
    C -- cancelled --> F[Still covered, asks again] --> C
```

What covers Gem while the lock is on:

```mermaid
flowchart TD
    A[Something opens over Gem] --> B{What?}
    B -- app switcher --> C[Covered]
    B -- another app or the Home Screen --> D[Covered, lock period starts]
    B -- the phone locks --> L[Lock period starts]
    B -- Control Center, Notification Center or the notification shade --> E[Covered while open, back unlocked]
    B -- Face ID, Touch ID, passcode, notification permission or paste prompt --> F[No cover]
    B -- first photos or camera access prompt --> G[Covered behind the prompt]
```

```mermaid
flowchart LR
    A[Add node] --> B[Type, paste or scan URL] --> C{https with a dotted host name?}
    C -- no --> D[Invalid URL under the field, Import off]
    C -- yes --> E[Check: Chain ID, In Sync, Latest Block against the Gem Wallet Node, Latency] --> F{Answers for this network and not behind it?}
    F -- no --> G[Error in its own row below the field, Import off]
    F -- yes --> H[Import] --> I[Node selected]
```

```mermaid
flowchart TD
    A[App launches, a newer release exists] --> B{Version skipped before?}
    B -- yes --> N[Not offered again]
    B -- no --> D{Required?}
    D -- yes --> E[New update available! with Update, no Skip]
    D -- no --> F[New update available! with Update and Skip]
    F -- Skip or close --> G[Version skipped]
    A --> U[Update offered in About Us]
```

## Expected results

| When | Expected | Why |
|---|---|---|
| A currency has no exchange rate | Currency does not offer it | |
| The user picks a currency | every value in the app converts at once | |
| The user opens Language | the system's per-app language setting opens | |
| Hide Balance is turned on | balances are masked everywhere, with no prompt | |
| Gem opens with the lock on | nothing of the wallet shows until the user unlocks | |
| The unlock prompt is open | Gem stays covered behind it | |
| On a Mac, Gem is locked and comes back to the front | one unlock prompt opens and stays until it is answered | the prompt takes the menu bar from Gem, which is not leaving Gem |
| A push is tapped or a link opens Gem while the lock is on | the target opens, and the wallet switches if it must, only after the user unlocks | nothing moves behind the cover; Android holds the pending route the same way |
| The lock period has passed, whatever the app was doing | the lock re-engages | |
| The user returns before the lock period passes | the app stays unlocked, and the period starts again the next time the user leaves the app | time spent in the app never counts, so a Face ID prompt for a transaction is not followed by an unlock prompt |
| The lock is on and the user opens the app switcher or leaves Gem | Gem is covered in the app switcher | balances and addresses stay hidden from anyone looking at the switcher |
| The user opens Control Center, Notification Center or the notification shade, to change brightness say, and comes back | Gem is covered while it is open and comes back unlocked | that is not leaving Gem; the lock period starts when the user moves to another app or the Home Screen, or the phone locks |
| The lock is on and Gem asks for Face ID, Touch ID, the passcode or notification permission, or to paste | the screen stays as it is | the cover is for leaving Gem, not for Gem's own prompts |
| The lock is on and Gem asks for photos or camera access the first time | Gem is covered behind the prompt | these prompts appear once |
| The user opens the app switcher while one of those Gem prompts is open or closing | Gem is covered once the user moves to another app or the Home Screen | Gem cannot tell the switcher from its own prompt closing |
| A WalletConnect request is open when the lock period passes | the lock still re-engages; the request cannot hold it off | |
| A sheet or dialog is open when the lock re-engages | the lock covers it, cancelled prompt or not, and it is still open after unlocking | nothing Gem shows sits above the lock |
| The phone is turned or the appearance changes while the unlock prompt is open | the same prompt stays open and unlocks the app | Android recreates the screen; cancelling the prompt then crashed the app |
| The phone is turned or the appearance changes while Gem is locked with a sheet or dialog open | the lock covers everything, cancelled prompt or not, and the sheet or dialog is open again after unlocking | Android recreates the screen, and its content waits for the unlock |
| The phone is turned, or the appearance, text size or language changes, while Gem is unlocked | Gem stays unlocked, and a transaction prompt open at the time still completes | that is not leaving Gem; Android recreates the screen, and counting it as leaving asked to unlock again with Immediately and kept Confirm loading for 5 minutes |
| The lock is on but the device passcode was turned off | the lock stays and says the device passcode is off and must be turned on to open Gem | the lock relies on the device passcode, so there is nothing else to unlock with |
| The user turns the push switch on | the app asks the system for permission; once the system has asked, the system settings open instead | the system shows its own prompt only once |
| The user turned the push switch on, allows notifications in the system settings and returns to Gem | the switch shows on | the user already chose push; only the permission was missing |
| The user turned the push switch off and allows notifications in the system settings | the switch stays off | the system permission does not override the user's choice |
| Notifications are turned off in the system settings and the user returns to Gem | the switch shows off, and the app offers push again like any device without the permission | the switch shows whether pushes can arrive |
| A wallet is created or imported, including one that was already on the device | the app offers push right after | |
| A network API does not expose a latest block, such as HyperCore | the node row shows a dash for Latest Block and still measures the API response latency | a missing capability is not a failed node |
| A network's selected node is no longer offered, because an update removed it or the added node is gone | from the next launch the network uses the US Gem Wallet Node and Networks shows it selected | a node the app no longer lists may no longer answer |
| The user confirms deleting an added node | the node is removed, and if it was selected the US Gem Wallet Node takes over | |
| The user cancels deleting an added node | the node stays in the list as it was | |
| The user types spaces around a node URL that was already checked | the check result and Import stay | spaces are not part of the URL, so the node is the same |
| The user types a node URL that is not https or whose host is not a dotted name, such as `rpc..example.com` | both apps say Invalid URL under the field and Import stays off | the app rejects the address before asking any node, so the error names the address and not the connection |
| The node does not answer, or answers for another network | both apps show the error in its own row below the field and Import stays off | the address is valid, so the error belongs to the check, as a failed token lookup does |
| The user taps the error row of a refused node | both apps open the Why Can't I Add a Custom Node page of the docs | the row names what failed; the page says how to fix it and warns about the fake balance scam |
| The node's block height is behind the Gem Wallet Node by more than 30 blocks, and never less than 5 minutes of blocks | both apps say "This node is behind the network and may show wrong data" below the field and Import stays off | such a node shows old or made-up balances, as a private copy of a network does in scams that then ask to pay "gas"; the height is compared, not the block time, so a wrong phone clock does not refuse a good node; when the Gem Wallet Node does not answer, a latest block older than the same margin is refused instead |
| The app has offered push | it asks again no sooner than 30 days later, unless the user turned push off, or notifications are not allowed after the system has asked | after a refusal only the system settings can turn notifications on, and opening them unasked would interrupt the user |
| The user taps a push | the app switches to the wallet the push belongs to, then opens the transaction, the asset or the chat | |
| The user taps Update in the Mac app | the DMG of that version downloads, and Update App in About Us downloads the latest DMG | the Mac app is installed from a DMG, not a store |
| The user long-presses Version | Developer turns on or off | |
| After the fifth launch | the app asks once for a store review | |

## Platform differences

| When | iOS | Android | Expected |
|---|---|---|---|
| The lock is on and Gem is in the app switcher or behind a system panel | covered with the Gem logo | covered with Gem's background color, without the logo | Intentional: Android saves the switcher preview before Gem can draw a cover and allows only a color in its place, so the cover uses the same color and coming back goes straight from it to the app |
| The device passcode is off while the lock is on | the lock screen explains it in text | the lock screen explains it and opens screen lock setup | Intentional: iOS has no public way to open passcode settings |
| The user presses Back on the lock screen | not applicable | Gem goes to the background, as Back does on its first screen | Intentional: iOS has no Back |
| The user opens Developer | includes a deep link URL tool | includes a platform store setting | Intentional (developer-only) |
| The build cannot push (F-Droid) | not applicable | Settings does not list Notifications, so neither the push switch nor Price Alerts is reachable | Intentional: the build has no push service |

## Rules

- Adding a display currency must not break older app versions.
- Nothing is pushed without the user's permission.
- Every push plays the phone's default sound; the user turns it off in the phone's settings.
