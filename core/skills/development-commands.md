# Development Commands

Use the `just` task runner from `core/`, or `just core <recipe>` from the repo root. First-time machine setup, including the mbx build cache, is in [Setup](setup.md).

## Build and Test

```sh
just build                      # Build the workspace
just clean                      # Clean workspace build artifacts
just test                       # Run workspace unit tests
just test <CRATE>               # Run unit tests for a specific crate
just test <CRATE> <FILTER>      # Run matching unit tests in one crate
just test "" <FILTER>           # Run matching workspace unit tests
just test-integration           # Run the live chain, swap, fiat, NFT and price tests, serially
just test-database              # Run the Postgres-backed storage tests
just check-swap-contracts       # Quote every bound swap route live and run the Confirm check on each
just build-integration-tests    # Compile every unit and integration test without running them
just test-ci                    # CI: run workspace unit tests from the build-integration-tests build
just fuzz [SECONDS]             # Fuzz every target in fuzz/ in parallel (default 600s); crash inputs land in fuzz/artifacts/<target>/
```

`just test <CRATE>` needs a library target. For a binary-only package such as `generate`, run `cargo test --locked -p generate --bins --all-features`; for a test under a crate's `tests/`, run `cargo test --package <CRATE> --test <NAME> --features <FEATURE>`.

The filter matches test names (for example, `just test gemstone services::assets`), and Cargo accepts only one, so run several as separate commands. Check the test count so an unmatched filter is not mistaken for coverage. If parallel Cargo commands contend on workspace locks or do not return a clear final status, rerun the closing checks one at a time.

CI runs `just build-integration-tests` and then `just test-ci` with the same flags and features, so the second step compiles nothing and the two step times show build and test run separately.

## Code Quality

```sh
just lint                       # Clippy as CI runs it, with warnings as errors
just fix                        # Auto-fix clippy issues
just unused                     # Report unused dependencies
just outdated                   # Report outdated dependencies
just audit                      # Report dependencies with known vulnerabilities
```

Before committing or pushing Core changes, run `just lint`. It adds the lints in `clippy_lints` and runs clippy a second time in release, where testkits do not exist, so production code that calls a mock fails. Per-crate clippy checks provide focused feature coverage and do not replace it.

Most chain crates declare `default = []` and gate whole modules behind features: `gem_bitcoin` keeps `signer/` behind `signer`. A crate whose tests need its gated modules lists itself under `[dev-dependencies]` with those features, for example `gem_bitcoin = { path = ".", features = ["rpc", "signer"] }`, using only features the workspace build already enables. `cargo test -p <crate>` and `just test <CRATE>` then compile the tests CI runs, without the integration features. A lib-only `cargo clippy -p <crate>` skips dev-dependencies and compiles only the default set, which reads as a pass: lint with `--all-targets` or the feature that compiles the changed path, for example `cargo clippy -p gem_bitcoin --features signer --all-targets -- -D warnings`.

The reqwest-backed clients (`ReqwestClient`, `ReqwestGrpcTransport`, `NativeProvider`) live in `gem_reqwest`, which only server apps, tools and tests depend on. Cargo unifies features across the workspace, so a normal dependency on reqwest from `gem_client`, `gem_jsonrpc`, a chain crate or `swapper`, even an optional one behind an integration feature, makes every crate on the app path wait for the TLS stack. Chain crates and `swapper` list `gem_reqwest` under `[dev-dependencies]` and keep the code that builds live clients under `#[cfg(test)]`.

## Dependency Hygiene

`just unused` checks all workspace targets and features. Before removing a reported dependency, check target-specific uses, feature activation, and procedural macros. It does not check dev-dependencies; use `cargo machete` as a supplementary audit when needed.

Registry dependencies resolve only to versions published at least seven days ago (`.cargo/config.toml`). Existing locked versions remain usable, so use `--locked` for verification. The cooldown does not apply to `cargo install` or registry entries without publication timestamps. For an intentionally reviewed urgent update, override only that command with `CARGO_RESOLVER_INCOMPATIBLE_PUBLISH_AGE=allow cargo update -p <crate> --precise <version>`.

Resolve `Cargo.lock` merge or rebase conflicts by taking the union of the two committed versions, never by letting Cargo regenerate the file: a fresh resolve moves unrelated crates to whatever the local registry cache offers, and that can differ from crates.io and break CI. Validate the result with `cargo metadata --offline --locked`, and run the follow-up checks with `--locked` so Cargo cannot rewrite the lock silently.

## Database

```sh
just setup-services             # Start Docker services (PostgreSQL, Redis, Meilisearch, RabbitMQ)
just migrate                    # Run Diesel migrations
```

## Mobile

```sh
just gemstone install-ios-targets       # Install iOS Rust targets
just gemstone install-android-targets   # Install Android Rust targets and cargo-ndk
just gemstone install-ndk               # Install the Android NDK
```

## Generating Bindings (When Core Changes Affect Mobile APIs)

[Cross-Platform Awareness](../../skills/cross-platform-awareness.md) decides when generation and app verification are required. For the apps, `just generate-stone` from the repo root builds the iOS library and bindings, and the Android Gradle build regenerates its own. To inspect bindings on their own:

```sh
just gemstone bindgen-swift     # gemstone/generated/swift/
just gemstone bindgen-kotlin    # gemstone/generated/kotlin/, copied to gemstone/android/gemstone/src/main/java/uniffi/
```
