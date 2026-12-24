# App Lock and Authentication

One switch in Settings, Security turns on two separate checks of the device owner by Face ID, Touch ID, fingerprint or passcode:

- **App lock** covers the whole app until the owner unlocks it.
- **Authentication for an action** guards sending, signing and showing a secret phrase or private key. An unlocked app still asks.

With the switch off, neither check runs. Changing the switch always asks.

User-facing rules: [Settings](product/settings.md), [Transfer](product/transfer.md). Password storage: [Keystore v4](KEYSTORE_V4.md).

## App lock

Gem locks when it opens, and when the user returns after more than the lock period away.

### iOS

```mermaid
stateDiagram-v2
    state "Prompt open" as Prompt
    state "Unlock button" as Button
    [*] --> Locked: Gem opens
    Locked --> Prompt: Gem is active
    Prompt --> Unlocked: owner confirmed
    Prompt --> Button: cancelled or failed
    Button --> Prompt: Unlock tapped
    Prompt --> Locked: phone locked
    Unlocked --> Locked: back after the lock period
```

### Android

```mermaid
stateDiagram-v2
    state "Prompt open" as Prompt
    state "Gem closes" as Closed
    state "Short pause" as Pause
    [*] --> Locked: Gem opens
    Locked --> Prompt: Gem is active
    Prompt --> Unlocked: owner confirmed
    Prompt --> Pause: cancelled or phone locked
    Pause --> Prompt: asks again
    Prompt --> Closed: authentication unavailable
    Unlocked --> Locked: back after the lock period
```

| While Gem is locked | iOS | Android |
|---|---|---|
| Owner confirmed | unlocks | unlocks |
| Cancelled | shows an Unlock button | asks again |
| Phone locked during the prompt | asks again on return | asks again on return |
| No passcode on the device | says the passcode is off | offers to set up a screen lock |

## Authentication for an action

iOS asks while the wallet password is read, because the Keychain protects the password itself. Android asks first and reads the password after.

### iOS

```mermaid
flowchart TD
    Tap[Confirm tapped] --> Read[Core reads the password]
    Read --> Prompt[System prompt]
    Prompt -- owner confirmed --> Sign[Core signs]
    Prompt -- "cancelled, not recognised or phone locked" --> Stay[Confirm stays open, no error]
    Read -- other Keychain error --> Error[Error alert]
```

### Android

```mermaid
flowchart TD
    Tap[Confirm tapped] --> Prompt[System prompt]
    Prompt -- owner confirmed --> Read[Core reads the password]
    Read --> Sign[Core signs]
    Prompt -- "cancelled or phone locked" --> Stay[Confirm stays open, no error]
    Prompt -- "too many attempts or unavailable" --> Message[Confirm stays open, short message]
    Read -- read fails --> Error[Error shown]
```

| During the prompt | iOS | Android |
|---|---|---|
| Owner confirmed | the action runs | the action runs |
| Cancelled | the screen stays, no error | the screen stays, no error |
| Phone locked | the screen stays, no error | the screen stays, no error |

If the lock period passed while the phone was locked, Gem asks to unlock first and then shows the same screen.

## Rules

- With the switch on, nothing is signed or shown until the system confirms the owner.
- iOS reports a prompt ended by locking the phone and one ended without a match with the same code, `errSecAuthFailed`. `getPassword` treats both as cancelled; every other Keychain error except the user's own cancel stays visible.
- Android code that reads a secret must call `requestAuth` first. On iOS the read asks by itself.

## Code

| | iOS | Android |
|---|---|---|
| App lock | [`LockSceneViewModel`](../ios/Features/Settings/Sources/Lock/ViewModels/LockSceneViewModel.swift) | [`LockViewModel`](../android/features/settings/viewmodels/src/main/kotlin/com/gemwallet/android/features/settings/viewmodels/lock/LockViewModel.kt) |
| Action prompt | [`GemstoneKeystorePassword`](../ios/Packages/GemstoneServices/Sources/Stores/KeystorePasswordStore.swift) | [`SystemAuthenticator`](../android/app/src/main/kotlin/com/gemwallet/android/SystemAuthenticator.kt) |
| Lock period and retry pauses | [`rules.rs`](../core/gemstone/src/services/security/rules.rs) | the same |
