# Quality Checks

Use narrow checks while iterating, then the closing matrix for the changed area's risk. Confirm the checkout and directory first, enable features compiling the changed path, and verify filters ran a nonzero test count. Rerun contending concurrent checks individually; see platform development-command guides for tool caveats.

## Iteration Matrix

| Change Type | Inner Loop Checks |
|-------------|-------------------|
| iOS presentation-only SwiftUI | `cd ios && just build-package <PACKAGE>` |
| iOS ViewModel, formatter, validation, or display-model behavior | `cd ios && just test-package <PACKAGE>` when package tests exist; otherwise `just build-package <PACKAGE>`<br>Use `just test <TARGET>` for app-hosted tests or new-target registration |
| Android presentation-only Compose or resource change | `cd android && ./gradlew :<module>:assembleDebug` |
| Android ViewModel, formatter, validation, or display-model behavior | `cd android && ./gradlew :<module>:assembleDebug`<br>`cd android && ./gradlew :<module>:testDebugUnitTest` when a targeted test exists or is added |
| Core-only Rust change with no mobile API impact | `cd core && just test <CRATE>` |
| Core change that affects mobile bindings or shared models | `cd core && just test <CRATE>`<br>`just generate`<br>then targeted mobile compile until app integration is ready |
| Shared localization input change | `just localize`<br>then targeted app/package/module compile where generated strings are consumed |

## Closing Matrix

| Change Type | Minimum Closing Checks |
|-------------|------------------------|
| iOS presentation-only SwiftUI | `cd ios && just build-package <PACKAGE>`<br>[Proof](#proof-of-done) |
| iOS ViewModel, navigation, app wiring, or behavioral UI change | `cd ios && just build`<br>`cd ios && just test <TARGET>` or `cd ios && just test`<br>[Proof](#proof-of-done) |
| Android presentation-only Compose or resource change | `cd android && ./gradlew :<module>:assembleDebug`<br>[Proof](#proof-of-done) |
| Android ViewModel, navigation, app wiring, or behavioral UI change | `cd android && ./gradlew assembleGoogleDebug` or build the affected app/module variant<br>`cd android && ./gradlew :<module>:testDebugUnitTest` or `cd android && ./gradlew test`<br>[Proof](#proof-of-done) |
| Core-only Rust change with no mobile API impact | `cd core && just test <CRATE>`<br>`cd core && cargo clippy -p <crate> --all-features -- -D warnings`<br>`cd core && just lint` (same command and extra lint flags as CI) |
| Core change that affects mobile bindings or shared models | Core-only checks above<br>`just generate`<br>`just ios build`<br>`just android build` |
| Shared localization input change | `just localize`<br>Rebuild the affected app(s) if the generated strings are consumed by the change |
| Core enum mapper change (`Gemstone+Localized.swift`, `Gemstone+Style.swift`, `GemstoneText.kt`, `GemstoneStyle.kt`) | `just check-mappers` |
| New or removed `#[uniffi::export]` function | `just check-ffi` |
| Code, workflow or guidance a boundary rule reads (`python3 scripts/check-boundaries.py --list`) | `just check-boundaries` |
| Documentation-only change | `git diff --check`<br>`just check-docs`<br>Inspect changed links, paths, commands, and instructions |

`just check-boundaries` needs `python3` 3.11+ on `PATH`. Repo Checks runs `check-mappers`, `check-docs`, `check-ffi`, and `check-boundaries` on every PR. When removing an unused FFI export Core still calls, keep its body and drop only `#[uniffi::export]`.

Navigation, app wiring, wallet-critical UI, security-sensitive code, Room migrations, signing, transaction construction, wallet import/export, secrets, and auth flows are never presentation-only; use the stricter platform and [Security](security.md) checks. Core feature and CI lint details live in [Core Development Commands](../core/skills/development-commands.md#code-quality).

## Lint and formatting

Run `just ios lint` or `just android lint` from the repo root; Core's closing row includes `just lint`. When formatting is requested, format only task-changed files from the platform directory (`swiftformat --config .swiftformat <files>`, `ktlint --format <files>`, or `rustfmt --config skip_children=true <files>`), preserving unrelated edits. Required generation still runs.

Code changes require a real build or test for the changed area; inspection cannot substitute. Report exact commands and results, separating deterministic tests, compile-only checks, gated live tests, skipped tests, and expected failures. If a broad suite fails outside the changed path, rerun the narrow check to separate regressions from pre-existing failures and report both; a targeted pass does not turn the failed broad suite into a pass.

## Proof of Done

Checks show code compiles and unit rules hold; proof shows the result for each change kind below. Capture it once after closing checks, and recapture only what later fixes change.

When a check or proof needs something that is missing (a simulator or emulator, a fresh Gemstone build, Maestro, local services), run its documented setup first. Ask the user only when that setup fails or needs something only they can provide, such as credentials, a physical device, or a tool install. Finish independent work first and ask once. Never silently downgrade to compile or unit checks: if it stays blocked, report the proof as missing and why.

| Change kind | Proof |
|---|---|
| UI | A running-app screenshot of the base and of the change per affected platform; a recording or [Maestro](testing-maestro.md) run for flows and transitions |
| Bug fix | A test or repro that fails on the base and passes on the change |
| Logic | The tests that pin it; a live call or transaction hash for chain or provider changes |
| Architecture or data flow | A before and after Mermaid diagram |
| Performance or size | Before and after numbers from the same setup |

Never capture secret screens or material; prove those with tests.

## Ready-to-Commit Batch

Run the closing matrix once the change is stable: required generation → lint → targeted tests → builds → [proof](#proof-of-done). If checks change source or require fixes, return to the narrow loop and rerun affected final checks. [Cross-Platform Awareness](cross-platform-awareness.md) owns generation and parity requirements.

Run `just generate-stone` before iOS checks to rebuild the linked Core library and bindings. Android app builds generate their bindings and native libraries. Gradle builds and fingerprints the host library before unit tests, including single-module runs.
