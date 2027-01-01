# Maestro UI Testing

Maestro (`docs.maestro.dev`) drives the installed app on a booted simulator or emulator. Use it for user journeys that must behave the same on iOS and Android: one YAML flow runs on both, switching apps by `appId`.

Do not port the native UI tests into Maestro: `ios/GemUITestsAppTests` (XCUITest, run in CI by `.github/workflows/ios-ui-tests.yml`) and Android Compose tests (Robolectric `integration` tests). `.github/workflows/ui-tests.yml`, started by hand or by another workflow, runs the smoke and native suites.

## When to Use What

| Situation | Verify with |
|-----------|-------------|
| A journey or navigation that must stay identical on both apps (import, receive, send, swap) | **Maestro flow** |
| Pure logic: mappers, formatters, validators, display models, ViewModel state | **Unit test** ([Quality Checks](quality-checks.md)) |
| Platform-specific mechanics: permission dialogs, deep links, XCUITest interruption monitors, Compose semantics | **Native UI test** |
| Static screen with no interaction, visual polish/spacing, single-platform micro-interaction, copy/localization-only | **Not worth a flow** |

If a unit test can assert the same rule, write the unit test. Add a flow for a regression-prone journey or when asked, not on every UI change.

## Setup

- **Install**: `curl -fsSL "https://get.maestro.mobile.dev" | bash`. `maestro --version` must match the release CI pins, with its SHA-256, in `.github/actions/setup-maestro/action.yml`.
- **iOS simulator** needs Xcode Command Line Tools (`xcode-select --install`); Maestro installs its own xctest driver on the first simulator run.
- **Build and install the app first**: a flow never sees your source tree. Run `just ios run` / `just android run` before a flow, and reinstall after any structural, rename, or DI change (Android hot-swap silently skips those).
- **Always pass the device**: a simulator and an emulator are usually both connected. `maestro list-devices` lists simulator UDIDs and emulator ids such as `emulator-5554`; the app ids are `com.gemwallet.ios` and `com.gemwallet.android`.

```bash
maestro --device <id> test -e APP_ID=com.gemwallet.android flow.yaml
```

## Smoke Suite

`just maestro-smoke <ios|android>` runs every top-level flow in `maestro/smoke` with the dedicated test seed and writes screenshots and failure details to `build/maestro/<platform>`. It boots its own automation device, the "Gem Maestro" simulator or the `Gem_Maestro` emulator (created if missing), and installs the current local build on it.

- Run one platform at a time: both drivers use local port 7001, and a concurrent run fails every flow at once.
- There are two journeys, one per kind of user: `create_wallet` (a new wallet) and `import_wallet` (the test seed, which has a known address and transactions). Each starts from a clean install, then runs the same tour of screens in `subflows/`; add a new screen check there so both get it.
- The tour never creates, renames or deletes a wallet, so it can run on a device that holds a real wallet; the journeys do that afterwards.
- Each tour step starts with `launchApp` to return to the wallet home, and a step that changes state restores it (the asset toggle) or checks it first (the price alert), so it can be rerun on its own.
- Primary buttons (iOS `StateButton`, Android `MainActionButton`) carry the `main_action` id unless the caller sets its own.

## Authoring Rules

### Selectors

Select by `id`. A `text:` selector breaks in the app's ~30 other languages and can match several elements.

`id` maps to `accessibilityIdentifier` on iOS and the Android resource-id on Compose. A Compose `Modifier.testTag("…")` is exposed as a resource-id where a root sets `testTagsAsResourceId = true`: the nav host and the modal bottom sheet do ([`WalletNavGraph.kt`](../android/app/src/main/kotlin/com/gemwallet/android/ui/navigation/WalletNavGraph.kt)).

If the element has no id, **adding it to the app is part of writing the flow**, with the **same id string on both platforms**:

| Platform | Add the id | Existing example |
|----------|-----------|------------------|
| SwiftUI | `.accessibilityIdentifier("search")` | `AssetScene.swift` (`price`, `stake`, `earn`) |
| Compose | `Modifier.testTag("search")` | `WalletTopBar.kt`, `MainScreen.kt` (`mainTab`, `settingsTab`) |

`id` is a regex, so keep ids specific enough not to substring-match a neighbor.

### One flow for both apps

Write one flow per behavior with `appId: ${APP_ID}` and pass `-e APP_ID=` per platform. Never fork a flow per platform for shared behavior.

### Deterministic state

- `launchApp: { clearState: true }` for regression flows: `pm clear` on Android, a fresh reinstall on iOS. Expect the onboarding or lock screen after it.
- **Never mainnet funds or real keys.** Use only the dedicated test seed in `ios/GemUITestsAppTests/Types/UITestKitConstants.swift`.
- Assert structure and ids with `assertVisible` / `assertNotVisible` / `takeScreenshot`, never live prices or market data.
- **Never `sleep`** or use a fixed delay. For async work use `extendedWaitUntil` or `waitForAnimationToEnd`, keyed to a visible id.

### App lock

Keep app lock off in a flow: onboarding offers it, and a flow taps `skip`, as `maestro/smoke/subflows/finish_onboarding.yaml` does. Maestro cannot pass Face ID on a simulator, and once app lock is on, every `launchApp` lands on the lock screen. On an Android emulator, `adb -e emu finger touch 1` answers a fingerprint prompt while it shows.

### Text input

Use Maestro `inputText`, never `adb shell input text`, which drops characters in a Compose `BasicTextField` when focus does not stick.

## Authoring Aids

| Command | Use |
|---------|-----|
| `maestro studio` | Interactive selector/flow explorer |
| `maestro hierarchy` (`--compact` for CSV) | Dump the current screen's element tree to find ids |
| `maestro check-syntax flow.yaml` | Validate a flow |

Flows to copy: `maestro/smoke/create_wallet.yaml` (a journey of subflows), `maestro/smoke/subflows/appearance.yaml` (one screen check) and `maestro/android/connection_banner.yaml` (Android only).
