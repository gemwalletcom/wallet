# Project Overview

Use when you need the iOS module layout, navigation model, or where a new feature package belongs.

## Structure

The app is a modular SwiftUI application on the shared Rust core. Paths are relative to `ios/`:

- `Features/` — feature-specific UI, view models, tests, and test kits
- `Packages/` — shared primitives, components, formatting, localization, storage, and service layers
- `Gem/` — app composition, navigation wiring, and platform integration
- `core/` at the repo root — shared product rules and blockchain behavior; the app consumes its generated bindings

A feature package is one product area, named as its Android module ([Cross-Platform Awareness rule 7](../../skills/cross-platform-awareness.md)). Feature packages use the directories they need; this layout is not a scaffolding checklist:

```text
Features/[FeatureName]/
├── Package.swift
├── Sources/
│   ├── Scenes/
│   ├── ViewModels/
│   ├── Views/
│   ├── Types/
│   └── Navigation/
├── Tests/
└── TestKit/
```

## Architecture

- Use MVVM with SwiftUI and `@Observable` view models
- Construct screen dependencies in the factory and follow [Architecture § 8](../../docs/ARCHITECTURE.md#8-services-are-injected-never-constructed-at-a-call-site) for environment scope
- Use generated Core service protocols; do not add forwarding app services or protocols solely for testability
- Treat each feature or package as an independent Swift Package Manager module when possible

## Navigation

- Navigation is tab-based with independent `NavigationPath` stacks per tab
- `NavigationStateManager` coordinates navigation state
- Deep links route through the centralized navigation layer
- Register destinations with `navigationDestination(keyedBy:)`, never bare `navigationDestination(for:)`: SwiftUI matches a stack entry by position and type, so replacing a path with a same-type value at the same index keeps the old screen and its `@State` model. `keyedBy:` keys the screen by its route value, as Android keys an entry's ViewModel by its route
- Each tab is a `*NavigationStack` view (`WalletNavigationStack`, `ActivityNavigationStack`, `SettingsNavigationStack`): the root scene carries `.id(wallet.id)`, and every destination is registered beside it with `navigationDestination(keyedBy:in: wallet.id)`, never inside the keyed root. A destination inside the root is resolved by the old root when a push switches the wallet (`pendingWalletPath`), so the screen keeps the previous wallet; recreating the `NavigationStack` instead crashes on iOS 18.6
- App-level sheets have one owner: `NavigationPresenter.sheet` holds a single `NavigationSheetType?` and `MainTabView` hosts it. Feature view models keep their narrow `Binding` contracts (`isPresentingAssetInput`, `isPresentingWallets`, `isPresentingSupport`, `isPresentingWalletSheet`), each a projection of that one value, so `presenter.dismiss()` closes whatever is open. A sheet a root scene presents over itself only (Activity filter, scanner) stays in that scene's view model
