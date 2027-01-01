# Development Commands

Use the iOS `justfile` for every build and test. All xcodebuild recipes use the app project and share build settings, simulator, Gemstone linker flags and cache paths. A raw `xcodebuild` or `xcrun swift test` call with different settings also causes unnecessary recompilation; when you need a variation, start from the command `just -n <recipe>` prints.

Run the commands from `ios/`, or prefix them with `just ios` from the repo root.

## Choosing a Command

| command | use it for |
|---|---|
| `just check <Package>` | compile a platform-independent package with SwiftPM |
| `just check-test <Package>` | run a host-compatible package's tests with SwiftPM |
| `just build-package <Package>` | compile a UI package or feature |
| `just test-package <Package>` | default test loop for package changes, including UI and Gemstone-dependent packages |
| `just test <TestTarget>` | app-hosted tests, or verification that a target is registered in the app test plan |
| `just build-for-testing`, then `just test-without-building <TestTarget>` | repeated test-debug loops; omit the target for the whole plan |
| `just build` | verify app composition, navigation wiring, generated bindings, and linking |
| `just test` | run the whole app unit-test plan |
| `just test-ui` (same as `just test-integration`) | run the UI test plan on a reset simulator |
| `just test-upgrade <commit>` | import a wallet on an older build, then verify it on this one |
| `just build-mac` | compile check for Mac Catalyst |

SwiftPM builds for the host, so the two `check` recipes only cover packages that import neither UIKit nor SwiftUI, and among those only ones that do not link Gemstone can run their tests — the static library is built for the simulator. Everything with a UI or a Gemstone dependency uses the simulator through `just build-package` or `just test-package` while iterating.

`test-package Assets` is shorthand for `test AssetsTests`. Read the owning `Package.swift` for the package, scheme and `.testTarget` names; do not infer the package name from the test target. For packages with multiple test targets or different naming, use `just test <TestTarget>`. Confirm the expected tests executed; a successful command with zero selected tests is not verification.

The test recipes boot the simulator first. Package and targeted runs execute serially on it; the whole app plan runs in parallel clones.

`swift build` reports every error in the package; `xcodebuild` stops at the first failing target, so a compile-fix loop driven by `just build` costs one build per error batch. `just test` and `just test-package` build what they need, so a `just build` before them only adds a second build. For presentation-only SwiftUI work, build the owning package instead of the app.

Every build and test recipe fails on a warning in the app or a package; `Submodules/` is third-party code and only reports. Fix it at its source; never silence it. A file that is not recompiled does not repeat its warning, so a second run passing proves nothing.

## Core Library

Run `just generate-stone` after any Core change before building or testing iOS ([why](core-integration.md#rules)).

`just generate-stone release` (or `BUILD_MODE=release`) builds the device library in release. An Xcode simulator release builds the simulator library instead. `GEMSTONE_IOS_TARGETS` overrides the target list, for example `GEMSTONE_IOS_TARGETS=aarch64-apple-ios` for a debug build on a device, or `GEMSTONE_IOS_TARGETS=aarch64-apple-ios-macabi` before `just build-mac`.

The Mac app is Mac Catalyst on Apple Silicon only. `just build-mac` output is unsigned and therefore unsandboxed, so launching it would put the database and keystore in the real `~/Library/Application Support`. Run the Mac app signed, from Xcode.

## Generation and Other Recipes

```bash
just generate-models        # regenerate model types from Rust
just localize               # regenerate .xcstrings catalogs and typed Localized accessors
just spm-resolve-all        # resolve every package on its own
just clean                  # clean DerivedData and build artifacts
```
