# Project Overview

Use when you need the Android module layout, channel list, or where a new feature module belongs.

The app is Kotlin and Jetpack Compose on the shared Rust core, with Hilt, Room, OkHttp and Coil.

## Modules

- `app/` — application entry points, navigation, and Android integration
- `features/` — one module per product area, named as its iOS package, with `presents` and `viewmodels` submodules ([Cross-Platform Awareness rule 7](../../skills/cross-platform-awareness.md))
- `ui/` — shared Compose UI, themes, string resources, and the builders that render Core rows; `ui-models/` — the models they take
- `data/coordinators/` — app-side use cases that [Architecture § 5](../../docs/ARCHITECTURE.md#android) still allows
- `data/services/` — the Room store and its queries, the Core service adapters and their Hilt modules, and the native network provider
- `gemcore/` — shared models, generated primitives, Core-to-app mappings, and the shared test mocks
- `gemstone/` — builds the Rust library and exposes its generated UniFFI bindings through JNI
- `flavors/` — code for one distribution channel

Every library module takes its SDK levels, Java and Kotlin targets and packaging excludes from the root `build.gradle.kts`; its own build file holds only its plugins, namespace, features and dependencies.

Shared product rules and blockchain behavior stay in Core; [Architecture](../../docs/ARCHITECTURE.md) has the ownership contracts.

## Distribution Channels

Product flavors are distribution channels: `google` (default), `universal`, `solana`, `emerald`, and `fdroid`. All of them are declared in one matrix, `gradle/channels.gradle.kts`; select one with `-Pchannel=<name>`. Read [Android distribution channels come from one matrix](../../docs/ARCHITECTURE.md#android-distribution-channels-come-from-one-matrix) before changing channel wiring.
