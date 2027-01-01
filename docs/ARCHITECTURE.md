# Feature architecture

Use the relevant sections when changing shared feature behavior or its app integration. These are ownership contracts, not a mandate to migrate adjacent code. Resolve disagreements with source using [guidance precedence](../AGENTS.md#using-the-guidance).

## Find the Relevant Contract and Example

Read the contract and the named implementation, then the actual owner and callers being changed. Check the current signature before copying one. An open TODO is existing debt, not a second endorsed pattern. When updating this guide keep one exemplar per pattern and correct stale details in place.

| Task | Contract | Source to inspect |
|---|---|---|
| Pure feature rule | [§ 1](#1-rules-are-pure-and-have-a-test-that-flips), [§ 6](#6-where-derived-domain-answers-live) | [`price_alert/rules.rs`](../core/gemstone/src/services/price_alert/rules.rs), including its tests |
| Service orchestration and store port | [§ 2](#2-the-service-orchestrates-it-owns-its-store-and-depends-on-services), [§ 4](#4-the-store-trait-is-the-apps-only-persistence-obligation) | [`price_alert/mod.rs`](../core/gemstone/src/services/price_alert/mod.rs), [`store.rs`](../core/gemstone/src/services/price_alert/store.rs) |
| Screen state, list rows, or what a view may name | [§ 3](#3-return-one-record-that-answers-the-whole-question), [§ 5](#5-the-app-maps-it-does-not-decide) | [`fiat/session.rs`](../core/gemstone/src/services/fiat/session.rs), [`assets/model.rs`](../core/gemstone/src/services/assets/model.rs) |
| Sheets, dialogs, and in-flight actions | [App-side state](#the-apps-hold-one-value-per-fact-too) | [`PreferencesSceneViewModel.swift`](../ios/Features/Settings/Sources/Settings/ViewModels/PreferencesSceneViewModel.swift), [`SignMessageViewModel.kt`](../android/features/wallet_connector/viewmodels/src/main/kotlin/com/gemwallet/android/features/wallet_connector/viewmodels/SignMessageViewModel.kt) |
| App mapping, dependency ownership, or construction | [§ 5](#5-the-app-maps-it-does-not-decide), [§ 7](#7-at-most-one-core-service-observed-reads-are-queries), [§ 8](#8-services-are-injected-never-constructed-at-a-call-site) | The changed screen's view model and its factory or Hilt provider |
| List rows and sections | [§ 5](#a-list-row-renders-from-one-shared-row-model) | [`ListItemModel.swift`](../ios/Packages/Components/Sources/Types/ListItemModel.swift), [`ListItemModel.kt`](../android/ui/src/main/kotlin/com/gemwallet/android/ui/components/list_item/ListItemModel.kt), [`ListSections.kt`](../android/ui/src/main/kotlin/com/gemwallet/android/ui/components/list_item/ListSections.kt) |
| Loading UI | Shared [reuse rule](../skills/engineering-principles.md#clean-code-principles) | Current screen state first; [`LoadingView.swift`](../ios/Packages/Components/Sources/LoadingView.swift), [`LoadingScene.kt`](../android/ui/src/main/kotlin/com/gemwallet/android/ui/components/screen/LoadingScene.kt) |
| REST or JSON-RPC client | [§ 12](#12-a-clients-requests-are-one-enum-the-client-only-sends) | [`AptosClient`](../core/crates/gem_aptos/src/rpc/client.rs) for direct sends, [`TronGridClient`](../core/crates/gem_tron/src/rpc/trongrid/client.rs) for shared credentials, [`SolanaRpc`](../core/crates/gem_solana/src/jsonrpc.rs) for RPC |
| Tests and fixtures | [§ 10](#10-tests) and the platform testing guide | The owner's tests, [`primitives/src/testkit/asset_mock.rs`](../core/crates/primitives/src/testkit/asset_mock.rs) for fixtures, [`gem_client/testkit.rs`](../core/crates/gem_client/src/testkit.rs) for wire behavior |
| Async result freshness | [Session contract](#a-screen-whose-state-changes-is-a-session), [Performance](PERFORMANCE.md) | [Fiat session](../core/gemstone/src/services/fiat/session.rs), [retained confirmation](../core/gemstone/src/services/confirm/confirmation.rs) |
| Atomic writes and retries | [Store contract](#atomic-changes-concurrent-publication-and-query-contracts), [command outcomes](#a-command-names-its-commit-and-recovery-behavior) | [Native balance update](../ios/Packages/Store/Sources/Stores/BalanceStore.swift), [Android transaction runner](../android/data/services/gemstone/src/main/kotlin/com/gemwallet/android/data/services/gemstone/stores/PerpetualStore.kt); `BalanceStoreTests` and `BalancesDaoTest` are the paired adapter tests |
| Name a screen, view model, query or port | [Names](#names) | The same kind in the sibling app |
| Choose and complete a migration item | [Working one item](TODO.md#working-one-item), [screen coverage](TODO.md#screen-coverage-and-existing-infrastructure) | [Service map](#screen-services), [closing checks](../skills/quality-checks.md#closing-matrix) |

[Price alerts](#worked-example-price-alerts) are the worked example for a service change. The [service map](#service-map) lists existing owners and callers.

## The one rule

**Core decides. The apps ask, render, and store.**

Shared business decisions belong in Core: filters, thresholds, gates, ordering and the meaning of displayed state. Everything else is platform work: rendering, navigation, observation, secure storage, keychain and biometrics, the SQL that stores rows, and [intentional feature differences](#intentional-platform-differences-and-compatibility).

Migration does not require a session for every screen, an FFI call for every label, or replacing Room and GRDB. Use the smallest existing owner and delete the app path it replaces. Fix ownership violations in the path being changed ([engineering principles](../skills/engineering-principles.md#fix-causes-not-symptoms)) and record larger unrelated migrations in [TODO.md](TODO.md).

## Layout

```
core/gemstone/src/services/<feature>/
    mod.rs      the service: owns the feature flow and exported UniFFI methods
    rules.rs    pure feature decisions + their unit tests
    model.rs    feature records/enums and intrinsic behavior; only FFI types derive UniFFI
    store.rs    the trait each app implements over its own database
    error.rs    structured feature errors when GemServiceError is insufficient
```

Only the files the feature needs. A feature with no persistence has no `store.rs`.

## Names

The same thing has the same base name on both apps; only the platform's suffix or form differs, and each app uses its one form for every instance of a kind. When the base names differ, iOS is the reference. A feature module and its product page share a name ([Cross-Platform Awareness rule 7](../skills/cross-platform-awareness.md)).

| Kind | iOS | Android | Example |
|---|---|---|---|
| Feature module | `Features/<Name>` | `features/<name>` | `PriceAlerts` / `price_alerts` |
| Screen | `XScene` | `XScreen` binds the view model, `XScene` is stateless | `SwapScene` / `SwapScreen` + `SwapScene` |
| Screen view model | `XSceneViewModel` | `XViewModel` | `SwapSceneViewModel` / `SwapViewModel` |
| Screen UI state | — (the view model) | `XUIState` | `LockUIState` |
| User action | a view model method | `XAction` | `SwapAction` |
| Component or row model | `XViewModel` | `XUIModel` | `SelectableListViewModel` / `ContactRowUIModel` |
| Flow | `XNavigationStack` | `XRoute`, `XNavGraph` | `SetPriceAlertNavigationStack` / `StakeRoute` |
| Destination host | `XNavigationView` hosts one scene's sheets and destinations inside a stack it does not own; a view whose body is a `NavigationStack` is `XNavigationStack` | the route's composable | `StakeNavigationView` |
| Observed read | `XQuery` | `XQuery` | `PriceAlertsQuery` |
| Core service held by a view model | `service: any GemXServiceProtocol` | `service: GemXServiceInterface` | `GemPriceAlertServiceProtocol` / `GemPriceAlertServiceInterface` |
| Platform port | a protocol, implemented in the app | an interface in `gemcore/application/<area>/cases/`, implemented as `XImpl` or `XCoordinator` | `ObservablePreferences` |
| Test and mock | `XTests`, `X.mock()` in `TestKit` | `XTest`, `mockX()` in `testFixtures` | `SwapSceneViewModelTests` / `SwapViewModelTest` |

A file is named after its main type, one main type per file. Android spells `UIModel` and `UIState` with a capital `UI`, keeps `models` plural, and names a composable `XScreen` only when it binds a view model. A screen, its view model, route, action, state and tests all share the screen's base name.

## 1. Rules are pure and have a test that flips

A rule is a function or receiver method that takes values and returns an answer. It performs no I/O, holds no service dependency and does not read the clock: pass time in as a value. Pure does not mean exported: the module is `pub(crate) mod rules`, and § 6 decides what crosses.

Its test is named `test_<function_name>`, covers the meaningful cases together, and fails if the rule flips. `selectable_fee_assets` in [`confirm/rules.rs`](../core/gemstone/src/services/confirm/rules.rs) is the shape: assets, balances and prices in, the payable ones out, and a test with one funded and one empty balance. Verify changed rules using the shared [test-intent rule](../skills/engineering-principles.md#tests).

## 2. The service orchestrates; it owns its store and depends on services

A service composes rules with I/O. It may hold its own feature store and narrow platform ports. For another domain it depends on that domain's service, never its store: a store belongs to one owner, and reaching around that owner creates a second read path it cannot see.

Never introduce an `Arc` cycle to satisfy this rule. Inspect the dependency graph first, then split out a narrow query service, invert the dependency, or redesign the boundary. `GemWalletSessionService` is such a query service: it answers `get_wallets`, `get_wallet` and `require_wallet` and depends only on its two stores, so balance, subscription, device and asset discovery read wallets through it.

Three foreign holdings are kept, each because the owner already depends on the holder: `GemWalletSessionService` and `GemAvatarService` hold `GemWalletStore` (`GemWalletService` holds both), and `GemStreamSubscriptionService` holds `GemBalanceStore` (`GemBalanceService` holds the subscription service). They are exceptions, not a precedent: record why a holding is kept where it is declared. A store that is a platform port rather than a domain (`GemFileStore`, `GemWalletSessionStore`, `GemDevicePlatform`, `GemNotificationPermissions`) may be held by several services.

A service method is thin: gather inputs, call the rule, return. I/O sequencing, error propagation and empty-work short circuits may stay in the service (`GemConfirmService::fee_assets` in [`confirm/mod.rs`](../core/gemstone/src/services/confirm/mod.rs)). A feature error implements `From<GemServiceError>` once in `error.rs` ([§ 9](#9-errors)), so reads use `?` and keep `Cancelled` and `Offline`.

### Secure, fast, simple, powerful

**Secure:** a secret, a signature and a confirmation stay explicit and fail closed. **Fast:** the user waits only for work that must happen in order. **Simple:** one owner, on the path that already exists. **Powerful:** the shared rule covers the next chain, not a one-off beside it.

Reads that do not use each other's result run together: `futures::try_join!` when each call returns `Result`, `futures::join!` when a caller still matches a non-error outcome. [`get_transaction_preload`](../core/crates/gem_xrp/src/provider/preload.rs) for XRP is the small case. A step that needs an earlier result stays sequential ([staged load](#a-staged-load-names-what-each-stage-waits-for)). Do not overlap a write, a signature, or a step that must fail closed before the next one starts.

**Sync reads require an already-held value.** `GemWalletSessionStore.get_current_wallet_id` and preferences are synchronous. Database reads such as `GemWalletStore.get_wallet` stay async because Room must read off main, even though GRDB can read synchronously. Await them through their owner and reuse observed values for rendering. Never add a blocking DAO query or `runBlocking` to make the platforms look alike.

### Worked example: price alerts

| Layer | Source | What to copy |
|---|---|---|
| Core service | [`GemPriceAlertService`](../core/gemstone/src/services/price_alert/mod.rs) | `sync` reads the remote and local alerts, asks `rules::reconcile` for a diff, and commits a non-empty one with one `update_price_alerts` call |
| Store adapters | `GemstonePriceAlertStore` on [iOS](../ios/Packages/GemstoneServices/Sources/Stores/PriceAlertStore.swift) and [Android](../android/data/services/gemstone/src/main/kotlin/com/gemwallet/android/data/services/gemstone/stores/PriceAlertStore.kt) | each alert goes through the generated `toPrimitives()`, and alerts and deleted ids through one native write |
| Construction | [`ServicesFactory.swift`](../ios/Gem/Services/ServicesFactory.swift) and [`ViewModelFactory.swift`](../ios/Gem/Services/ViewModelFactory.swift); [`PriceAlertsModule`](../android/data/services/gemstone/src/main/kotlin/com/gemwallet/android/data/services/gemstone/di/PriceAlertsModule.kt) | Android binds the adapter, the concrete service for Core composition and the interface for app consumers |
| Screen | [`PriceAlertsViewModel`](../android/features/price_alerts/viewmodels/src/main/kotlin/com/gemwallet/android/features/price_alerts/viewmodels/PriceAlertsViewModel.kt), and `PriceAlertsQuery` on [Android](../android/data/services/store/src/main/kotlin/com/gemwallet/android/data/services/store/queries/PriceAlertsQuery.kt) and [iOS](../ios/Packages/Store/Sources/Queries/PriceAlertsQuery.swift) | `togglePriceAlerts` calls the service and rereads `isEnabled()` after the command, including on failure; the query separately observes the stored alerts |

### A stored node selection is always a node the chain offers

`GemChainSettingsService.check_node` owns URL validation, the network-id check and node status. `GemGateway`, `GemSwapper` and `GemSimulationService` take `GemNodeService` for the selected node; gateway preferences hold gateway state such as HyperCore agent data, never a second node selection. `GemNodeService::select_node` resolves a selection against the built-in and added nodes, and `GemAppStartService::run` re-resolves every stored selection before its network steps, replacing only one the user has not changed meanwhile, so a node an update removed is not used past the next launch.

### No trivial exports

An export earns its place by making a decision: an answer that depends on state, configuration, a chain rule or several values at once. If the answer depends only on the variant, such as an icon per row key or a title per enum case, the variant is the answer and the app maps it once in its [mapper](#one-mapper-per-app-names-every-core-key-it-renders). The one exception is a [projection](#a-row-is-projected-from-its-value-never-fetched-from-a-service).

**A fixed value is a generated constant, not an export.** A debounce, a timeout, a limit or a fixed list of options takes no input, so it lives in [`constants.rs`](../core/gemstone/src/constants.rs), which Core's own code reads, and `just generate-models` writes it to both apps as `GemConstants`. A constant is a number, a string, a duration (Swift `Duration`, Kotlin `kotlin.time.Duration`) or a list of enum cases. A record is not a constant; its fields are, and whoever needs the record builds it. A generator test fails when a checked-in constants file is stale. A value that depends on an input (a chain, a locale, a wallet) or is built by a formatter stays a function.

**An export loses its place when its last app caller goes**, because the generated interface, the wrapper and the mock requirement stay behind on both apps. `just check-ffi` reports every exported function and method that no app calls outside its tests, mocks and previews; a function Core still uses keeps its body and loses only the export, one nothing uses is deleted. `GemExplorerService` is the finished shape: only its constructor is exported, and every screen reads its explorer link through [its own screen service](#composition-services-are-reached-through-the-screen-service).

### A staged load names what each stage waits for

Write down a load that fans out and then narrows as a graph before anyone reorders it. [`GemConfirmService.load`](../core/gemstone/src/services/confirm/mod.rs) is the example:

```
        ┌─ preload ────────┐ metadata
        ├─ fee rates ──────┤
start ──┼─ scan ───────────┼──▶ validate scan ──▶ select fee rate ──▶ transaction load ──▶ confirm data
        ├─ simulate ───────┤                                          (metadata + gas price)
        └─ pending nonces ─┘
```

The five openers run together and every one is awaited before the first gate. The pending nonces are a local read of the sender's own pending sends, made only on the EVM chains `EVMChain::is_pending_nonce_supported` names; the preload's nonce becomes the first one at or above it that no pending send holds. What comes after is ordered for two reasons that are not interchangeable:

- **Data.** The transaction load needs the preload's metadata and the gas price of the selected fee rate. It needs nothing from the scan or the simulation.
- **Policy.** The scan verdict and the simulation gate the load anyway, because a rejected input must cost no provider work. A transport failure in the preload or the fee rates is reported before the scan verdict is read.

**The scanner fails open.** An outage yields no verdict and the send continues; only an explicit `is_malicious` or an unmet `is_memo_required` stops it. Changing that is a product decision, not a performance one.

**A WalletConnect simulation fails open too.** `GemSimulationService::simulate_send_transaction` returns an empty `SimulationResult` when no provider can answer, so that review looks the same as one of a request that changes nothing. A "simulation unavailable" warning was considered and not taken: an outage never blocks signing and never adds a row. The validation warnings computed before the simulation are unaffected.

Before moving any stage earlier, audit what it does on every provider: "load" is not a promise of read-only. HyperCore's swap and perpetual load creates and persists an agent keypair in the secure store and writes approval-cache preferences, so starting it before the scan verdict would provision durable credentials for transactions the scanner then rejects. An overlap needs that provisioning moved out of the load first, and every other family pinned as read-only.

The order is tested: a malicious verdict must leave the chain unasked, and a clean verdict must let the load through.

## 3. Return one record that answers the whole question

A screen that needs five things makes one call, not five. Core assembles the answer. `GemConfirmSnapshot` in [`confirm/model.rs`](../core/gemstone/src/services/confirm/model.rs) shows the three parts of the rule:

- **The record carries what the screen shows, not what Core signs with.** The signing input (gas, chain metadata such as UTXO lists, the raw simulation) stays in the Core object that owns the screen. The app gets display values, and asks that object for anything derived from the signing input, such as fee rate rows, instead of sending a record back.
- **A recoverable failure is a value, not an error.** An unaffordable transfer still has a fee, fee rates and a simulation to render, so Core keeps the amount as a `Result` beside the fee and the signing data it belongs to. A fee that exists always comes with what it would sign, so no screen can show one without the other. The error is the same `GemConfirmError` every confirm failure uses, carrying the `Asset` it names and a `GemBalanceRequirement` (required, available, shortfall), so it renders the same way from the load and the send.
- **State that travels together is one type.** An approval is `GemApprovalValue::Exact { value }` or `GemApprovalValue::Unlimited`, never a string plus a boolean the caller has to reassemble.

### A list row is a record of choices

Core returns what the row means (which name it shows, whether the symbol would repeat it, what sits underneath, what trails it) and the app turns each case into a widget. If both apps compute something for a row, it belongs in the record. A list whose entries are fixed and unconditional, such as the tab bar, stays app-side.

### The record carries the finished value, not the ingredients

An app that receives a number and a flag has to decide what to print, and two apps decide differently. The row carries the value and names the outcome:

```rust
pub enum GemNodeCheckRow {
    ChainId { value: String },
    InSync { state: GemNodeSyncState },
    LatestBlock { value: GemFormattedNumber },
    Latency { milliseconds: u32 },
}
```

`ChainId` arrives printable with its placeholder substituted, `LatestBlock` as a [`GemFormattedNumber`](#a-number-crosses-as-a-value-and-a-style-never-as-a-string-or-a-callback), and `InSync` as a named state, because a `bool` forces the app to decide what it means. `Latency` stays a number because its text is a localized template in the app's catalog.

Only the localized label for each case and the glyph, bundled image or colour for each named outcome map per platform. Anything else in a row model (a formatter, a placeholder, a ternary over a flag) belongs in the record. Never push the app's string catalog into Core through a foreign localizer: that is an FFI crossing per row. Text Core composes, such as a default wallet name, is a `GemLocalizedText` case.

The same holds for a value sent on the wire. Each app maps its own error type to a `GemWalletConnectRejectionReason`, and `reject_session` sends the CAIP-25 code and message for it, written once beside every other WalletConnect error code.

### A plain list is Core sections of one shared row, rendered by one builder per app

A title with a value, an amount, a label, a date, a link, an address to copy, a loading placeholder or an error is the same row on every screen. It crosses once, as `GemListRow` in [`models/list.rs`](../core/gemstone/src/models/list.rs):

1. **A screen's record returns `Vec<GemGroup>`** and declares no section or row type of its own. `GemAddressDetails::sections()` is the reference: `GemGroup::section(title, rows)` builds a titled group, `GemGroup::untitled(rows)` one with no header.
2. **The row carries the finished value**, and a row that owns its title answers it in Core (`GemBalanceRow::title()`).
3. **Titles are two shared enums**, `GemListRowTitle` and `GemListSectionTitle`, resolved in the app's [mapper file](#one-mapper-per-app-names-every-core-key-it-renders). A new title is a case there, never a per-feature mapper. A title that interpolates a value is a `GemLocalizedText` case, such as `ViewOn { name }`.
4. **One builder renders it, so a screen adds no rendering.** iOS `GemListRowView(row:)` in `PrimitivesComponents` and Android `GemListRowView` in `:ui` own the row container, the copy and its toast, opening a link, the loading spinner and the info button. A screen is then `GemGroupSections(rows:)` in a `List` on iOS and `gemGroupRows(sections)` in a `LazyColumn` on Android.
5. **A row that explains itself carries a `GemInfoTopic`.** `GemInfoTopic::sheet(platform)` composes the sheet (title and description keys with finished arguments, image, action), so each app maps one `GemInfoSheet` and wires only the action closure. A confirm error composes its sheet through `GemConfirmErrorInfo::sheet(platform)`, which keeps the topic every row carries small.
6. **A row that acts carries a `GemRowAction`**, read by `GemListRow::action()`. The builder reports it through `onSelect` or `onToggle` and the app performs it. `Url` also says whether the page opens in the app or hands off to the system (`GemUrlTarget`), and `Wallet` carries `SelectWallet` only when there is another wallet to pick.

A screen never re-titles or re-icons a row. A value only the device knows (an app version, a wallet count, the biometry name, a localized period) is passed into Core, which decides whether the row exists and what it holds. The regression to catch is a per-screen row enum, a per-feature title mapper or a second `switch` over the row in a scene.

### Three row families, and which one a list belongs to

Ask in order:

1. **Is the row a title with a value?** It is a plain `GemListRow`, the default.
2. **Does more than one list draw this shape?** It is a shared rich row: one record per family, reused by every list that draws it.
3. **Otherwise it stays with its screen.** The transaction header, swap progress and the confirm recipient row are drawn one way on one screen, so their records carry the finished values and the view decides which slot each lands in, with no layout enum. When a second screen starts drawing it, it moves to family 2.

| Shared rich row | Record | Lists that read it |
|---|---|---|
| Asset | [`GemAssetItemRow`](../core/gemstone/src/services/assets/model.rs) | wallet, network assets, search, select asset, buy, price alerts, perpetual markets and positions, fee assets |
| Transaction | [`GemTransactionRow`](../core/gemstone/src/services/transactions/model.rs) | activity, asset details, perpetual position |
| Wallet | [`GemWalletRow`](../core/gemstone/src/services/wallet/model.rs) | wallets list, wallet detail, confirm sender |
| Validator | [`GemValidatorRow`](../core/gemstone/src/services/stake/model.rs) | stake, earn, delegation |
| Balance | [`GemBalanceRow`](../core/gemstone/src/services/balance/model.rs) | asset details, address details |

A shared rich row lives with the service that owns its domain, because its payload is that domain's type. It does not contain a `GemListRow`; it reuses the smaller shared pieces (`GemFormattedNumber`, `GemCopy`, `GemListRowTitle`, `GemLoadState`). A plain section can hold one rich row, as `GemListRow::Wallet` does on confirm. A row that fills another row's slots returns that row's record: a perpetual market, a position, a price alert and a fee asset all return `GemAssetItemRow` next to their identity.

A `Gem…Row` record carries one row's data. Which fields a shared row shows on a given screen is a different type, named `…Style`: [`GemAssetRowStyle`](../core/gemstone/src/services/assets/model.rs) says how the asset row titles itself, whether it repeats the symbol, and what its subtitle and trailing hold. The app passes the store's `AssetData` and the currency to `asset_list_rows` with the style of the flow it is in (`GemSelectAssetFlow.row_style`), or to `wallet_asset_rows`, which applies the wallet style in Core. Pin and the account address stay on the app record; the app never re-declares the style enums.

### A screen of groups is one `GemGroupList`

`GemGroup` is the one section type Core returns. A screen that shows titled groups with a load state returns one `GemGroupList { groups, phase }`, and a fixed screen returns its `Vec<GemGroup>`; neither declares its own section or list records. UniFFI has no generics, so the row families a group can hold are cases of one enum, `GemListItem` in [`models/list.rs`](../core/gemstone/src/models/list.rs).

Core decides which groups exist, their order and titles, what each item holds, which one is selected, and the phase. A group that comes and goes carries a stable `id` (the asset id, the wallet id, or the fixed title) because two groups can share a display name, and both apps key their sections by it; a fixed screen's untitled groups have no id and are keyed by position. A title's icon maps once in `Gemstone+Style.swift`; Android headers are text only. `GemCurrencyService::list` is the reference: the Recommended and All groups, each dropped when the search leaves it empty, and an empty search-results phase when nothing matches.

Each app draws the whole list with one builder, iOS `GemGroupListView` and Android `LazyListScope.gemGroupList`, which owns headers, footers, item identity, the empty state and the error row. A family with its own interactions (connection, price alert, recipient, transaction detail, node, explorer) is drawn in its screen's slot. A screen that needs its own list around the groups (swipe to delete, navigation, a leading row of buttons) places the groups alone, iOS `GemGroupSections(groups:item:)` and Android `gemGroups(groups) { item, position -> }`, and keeps its own phase layout, as connections and price alerts do.

These keep their own records: a flat list that relies on its platform's edit-mode delete (contacts), a block layout whose sections are an order of different blocks (stake, earn, perpetual markets), a grid (NFTs), and the speed-critical windowed lists (wallets, wallet assets, transactions).

### A status is a plain row, never a screen's own view

A row whose value is a named outcome (a transaction's or delegation's state, an asset's, collectible's or dapp's verification) is a `GemListRow` inside the screen's sections, never a bare enum on the record for the app to turn into a row. `Label` draws it as text in a tone; `Verification` adds a status badge. Core decides whether the row exists (a verified asset has none, a dapp review always has one) and whether it explains itself (`info`).

The regression to catch: a view model that maps a Core enum to a status title, style or image; a per-feature status view or scene-drawn accessory; or a Core enum that restates a primitive's cases. The same outcome then looks different on each screen.

### A screen's load state is one Core state, and a failed refresh keeps what is shown

[`models/state.rs`](../core/gemstone/src/models/state.rs) holds the shared types. `GemLoadState` (`NoData | Loading | Data | Error`) is the one enum every screen uses, with the same cases as the apps' `StateViewType`. The record holds the state beside the value it loaded, and the Rust-side `GemLoad<T>` owns the transition: a successful fetch replaces the value, a failed one keeps a value already on screen, and only a screen with nothing to keep shows the error.

A screen therefore hands its record back for the next load, `refresh(details)` rather than `refresh(chain, address)`, and never re-derives the previous value from the sections it is rendering.

Do not restate this enum per screen. Every crossing is already on `GemLoadState`: `of` builds it from a `Result`, `into_result` reads it back, `refreshed` folds a sync into what the screen shows. iOS turns it into its view state with `GemLoadState.stateViewType(_:)`, Android in the row builders.

**A list whose rows come from a store query** takes a `GemListPhase` (`Rows`, `Empty { state }`, `Error { error }`) instead, and the scene switches over it without testing emptiness or the load state itself:

- `list_phase(state, has_rows, empty)` is the one shared call. It takes a flag, never the rows, so a list does not cross FFI on every render to ask whether it is empty. No list gets its own wrapper around it.
- `GemListPhase::local` is for a list read only from the store; `GemListPhase::once_loaded` is `None` until the first sync answers (stake delegations, earn positions). A list whose empty state never changes reads it once with `empty_state(kind)`.
- The refresh is told nothing about the screen and returns the sync's own outcome (`GemLoadState::of`): rows already on screen stay with no error, and an error takes the place of the empty state, drawn as the shared error row.

### One copy model for every address, phrase and key

`GemCopy` in [`models/copy.rs`](../core/gemstone/src/models/copy.rs) holds the value that reaches the clipboard, the shortened value the toast shows, and the `GemCopyKind`, which decides whether it is sensitive and when the clipboard expires. A per-call-site `isSensitive` flag is how a screen copies a private key without marking it sensitive.

A row that offers copying carries the model rather than the pieces. Every copy and Paste goes through one clipboard per app, iOS `Clipboard` and Android `rememberClipboard()`, whose Paste plays the Error [haptic](PRODUCT.md#haptics) when the clipboard is empty. A screen never touches the system clipboard itself.

### A row is projected from its value, never fetched from a service

`wallet_row`, `wallet_sections`, `secret_phrase_rows`, `transaction_rows` and `empty_state` are pure functions of the value, so they are exported as functions, not hung off a service. Reading a row must never require a service the screen does not otherwise have: that puts a second service into a view model, or a `service.walletRow(...)` call at the composition root. This is the one exception to [no trivial exports](#no-trivial-exports), because the value projected is a remote record and Rust allows no inherent `impl` for it.

A list projection takes the slim record its rows read, not the full domain record: `wallet_sections` takes `WalletListItem`, read from the wallets table alone, so no accounts cross FFI. A view model that already owns the screen's service still asks that service for anything that depends on state the service holds.

### A details screen gets a details record, not a row plus the object it came from

A details screen needs more than the list row: the identity it navigates with, the state it gates on, the one address it shows. Its details record carries the row and those answers, and the screen keeps no domain object for anything the record answers. [`GemWalletDetails`](../core/gemstone/src/services/wallet/model.rs) is the reference; `GemTransactionRow` and `GemTransactionDetailRows` are the same split for a transaction.

### A screen derives its record once and passes it down

Each derivation copies the inputs and result across FFI. On iOS derive the record once at the top of `body` (`let details = model.details`) and pass it to the subviews; on Android derive it once per emission in the view model's flow and collect it in Compose.

A view model getter that derives the record itself crosses again on every read; helpers take the already-derived value instead. Reading a field of a stored record is free, deriving inside an action is one crossing per tap, and a small pure projection used in one place can run inline.

Add memoization only for measured expensive repetition, with a complete input key and an owner that invalidates it; never to hide repeated getters or keep a second writable view state.

### Sections, actions and destinations are records too

- **Which sections show, and which empty state.** A screen that splits one list into positions, pinned, recents and results returns the sections with the list's phase, from the rows' ids and whether a search is running. `GemPerpetualMarketSession::view` is the reference. The app hands over ids, not counts, so nothing is counted twice.
- **Which row is which.** A section or row carries an `id` from Core: the entity's id, or the slot's name for a details row (`"date"`, `"fee"`). It stays the same while values change and rows come and go, so neither app derives identity from a position or a printed value. `just generate-models` makes every Gemstone record with a non-optional `id` field `Identifiable` on iOS, and Android keys lazy items by the same `id`.
- **Which actions the screen or row offers.** Core returns the available actions as cases and the app renders each as its own button (`GemStakeActionItem`, `GemHeaderButtonKind`, `GemAssetAction`, `GemFiatButtonAction`). An app that assembles the list is deciding what the user is allowed to do.
- **What a tap means.** The destination is Core's answer (`GemSelectRowAction`, `GemDelegationDestination`, `GemAcquireOption`); performing it is the app's, with [its own route type](#navigation-values-are-app-types). A destination that opens a link carries the link (`GemAssetBanner.destination`). A screen gets only the destinations it can open: the wallet screen's `GemWalletBannerDestination` holds no stake, activation or perpetuals case.
- **A limit comes with its answer.** `GemWalletSearchLimits` carries the limits and answers `has_more_assets(count)`, `has_more_perpetuals(count)` and `has_more_nfts(count)`; a limit that only names a number leaves each app to invent the comparison.

### A screen whose state changes is a session

A screen that only reads gets a record. Use a **session** when several user events share domain state and transition rules: an immutable record, event methods that return its next value, and one derived view state. A text field, one selection, navigation state or a secure-setting mirror alone does not need one; keep a pure projection such as `GemAmountEntry` when it already answers the screen.

`GemFiatSession` in [`fiat/session.rs`](../core/gemstone/src/services/fiat/session.rs) is the exemplar: `on_type_changed`, `on_amount_changed` and `on_quote_results` return the next session, and `view_state` answers the screen. The view model's work on an event is one line, such as `session = session.onTypeChanged(…)`.

- **The session is pure.** No `await`, store, clock or network. Work that needs those is a service call the app makes, and its outcome re-enters through an event.
- **What the session cannot know is an argument to `view_state`, not stored state.** The asset price and whether a URL is opening are the app's facts. Anything the screen already asked Core for belongs inside the session instead.
- **One `view_state` call returns one record**, [derived once and passed down](#a-screen-derives-its-record-once-and-passes-it-down).
- **A `Record`, not an `Object`**, so a state flow can skip an unchanged state and a Rust test can assert a whole screen as one literal.
- **One session per screen**, like [one Core service per screen](#7-at-most-one-core-service-observed-reads-are-queries).

Core has no observation primitive and no lifecycle, so the view model owns the task, the debounce, the cancellation and the navigation; the session owns the answers.

**Async outcomes identify the request that produced them.** Core checks whether the request still applies before changing domain state, including for failures. Native cancellation saves work but does not establish freshness. Reuse the owning request or input type; introduce a generation only if overlapping identical inputs require it.

A service-backed load returns a result carrying the request it answers, its [`GemLoadState`](#a-screens-load-state-is-one-core-state-and-a-failed-refresh-keeps-what-is-shown) and the value it loaded ([`GemPortfolioResult`](../core/gemstone/src/services/portfolio/session.rs), [`GemRewardsResult`](../core/gemstone/src/services/rewards/model.rs)). The session folds it with `on_result`, which drops an answer for a selection the screen has moved past and hands the rest to `GemLoad::data`. The view model holds no cancellation flag, and never pre-assigns a loading record and passes it back as the shown state: that throws away the rows a failed refresh is supposed to keep. [Performance](PERFORMANCE.md) requires rejecting obsolete wallet, asset and quote results.

### A screen's state is one phase enum, never a bag of flags

Core returns one enum with one variant per screen the user can see, never separate `is_loading`, `error` and `data` flags, and each app switches over it exhaustively. `GemChartPhase` (`Loading | Data | NoData | Failed`), returned inside `GemChartView` by [`GemChartService::view_state`](../core/gemstone/src/services/chart/mod.rs), is the exemplar.

- **The phase has one source of truth.** A session derives its phase from the loaded value, the last error and the loading facts, or stores a canonical phase, never both.
- **Empty is not a failure.** `NoData` is its own variant, so a series with one point renders the empty state instead of an error.
- **A progress flag that coexists with content is a field, not a variant.** `is_refreshing` sits beside the phase; anything that replaces the screen is a variant.
- **Everything the phase needs is inside the session.** The chart session carries its display currency, rate, zoom and pan, because the phase and the drawn window cannot be computed without them. The observed price record (`GemChartInput`) is the one argument, and the market, alert and link sections come from the same call, so they never run on a second async path beside the chart.

The app switches and stops: no `if isLoading` ahead of the switch and no `default:` inside it, so a new variant is a compile error on both platforms instead of a blank screen on one.

Chart data carries its own bounds, date style, plotted window and axis levels, and answers `index_at(fraction)` and `selection(index)`. The app maps the window onto the plot width, reports gestures as fractions of it, and derives no axis value through FFI on each frame.

### The apps hold one value per fact too

Presentation and in-flight state stay in the app and follow the same rule: values that can never hold together are one optional enum, and independent facts stay separate fields.

- **A screen's sheets are one optional type.** Each sheet is a case of `isPresentingSheet: XSheetType?` on iOS (`PreferencesSheetType`), presented with one `sheet(item:)`, or of one `rememberSaveable` enum on Android. Only `nil` closes it: a `Bool?` set to `false` is still non-nil and still reads as presented.
- **A sheet's header buttons always mean the same thing.** The user-facing rule is [Sheets](PRODUCT.md#sheets): X closes and saves nothing, the checkmark saves and closes, and a list opened from inside a sheet is a page of that sheet with a back arrow, never a second sheet.
  - A sheet that is only a list to pick one row from has no checkmark: the tap hands the pick over and closes the sheet, through `onFinishSelection` of `SelectableListNavigationStack` on iOS and `onSelect` of the sheet on Android.
  - In any other sheet a pick is a draft: the session holds what is saved, the sheet shows the draft Core answers for it, and only the checkmark hands it over; opening or closing the sheet drops it.
  - Android draws the header with `DialogBar` through the `title`, `onBack`, `onConfirm` and `actions` of `ModalBottomSheet`; iOS uses `ToolbarDismissItem`, `ToolbarConfirmItem` and `ToolbarClearItem`. `SwapDetailsBottomSheet` and `SwapDetailsView` are the pair to copy.
- **An action in flight is one flag, owned by the action.** The action checks it before it starts and clears it on a failure the user can retry; a success that closes the screen leaves it set, so the result cannot be sent twice. Resetting the input never clears it, because the work it guards is still running. `SignMessageSceneViewModel` and `SignMessageViewModel` hold the same flag on both apps.
- **Independent facts stay fields.** An alert for an async failure, a progress flag beside content and a run-once guard answer separate questions. Folding the alert into the sheet type would let an error close a sheet the user opened.

### A number crosses as a value and a style, never as a string or a callback

`GemFormattedNumber` in [`formatted_number.rs`](../core/gemstone/src/formatted_number.rs) carries the value, its `unit`, `display`, `notation`, `tone` and `rounding`. Core settles the precision, the abbreviation and the dust cut once, when the record is built (`GemFormattedNumber::currency`, `GemFormattedNumber::amount`); the app renders it with its own locale formatter through one `text()`. A row or view state never carries a bare `f64`, because that leaves each app to pick the style.

- **Precision, the adaptive rule, abbreviation and dust thresholds live in Core**, in [`number_formatter/src/precision.rs`](../core/crates/number_formatter/src/precision.rs) and `GemCurrencyStyle`, with tests that fail if a constant moves. Currency keeps at least two places, so `$0.90` never reads `$0.9`.
- **A perpetual price reads in its provider's places for the market**, never the currency ladder. `perpetual::rules::display_price` takes the market's asset, whose chain names the provider and whose decimals are the market's size decimals.
- **Sign, enclosure and tone are decisions too, one field each.** `notation` is plain, signed or parenthesised. `tone` says how the number reads: a price is `Plain` however it moves, a delta is coloured by its sign. Deriving the tone app-side from `value > 0` lets the two apps colour the same headline differently; each app maps `GemValueTone` to its palette once, in its style mapper.
- **Do not export a formatter as a foreign trait.** Every number would become a reverse crossing, and the session would no longer be pure.
- **Do not return a finished string.** Core's formatter is not locale-aware, so it regresses every locale that groups or separates differently. Currency symbols and their placement come from the platform's locale renderer; shared templates such as `GemAssetRate::text` take locale-rendered pieces.

**Exact quantities retain exact transport.** `GemFormattedNumber` uses `f64`, which suits approximate display quantities, not full-precision balances, approval limits or transaction-critical atomic amounts. Those remain `GemBigInt`/`GemBigUint` with decimals and the existing display policy. Do not introduce precision loss just to reuse a shared row. Counts, indices, timestamps, timeouts and storage or input values (`GemPriceUpdate`) need a display wrapper only when they are rendered.

### An app row model stores the row and nothing else

A model that copies fields out of a Core record is a partial twin: a field added in Core reaches the screen only after someone widens the copy. Holding the domain object and the row gives the model two places to answer the same question. Hold the record and read through it, or write no model at all: a shared view takes the Core record, or the `ListItemModel` or `ValueHeader` a mapper extension builds from it. `GemNodeRow` is the exemplar: the iOS scene draws its `listItem` extension and reads `row.canDelete`, and Android's `ChainNodeItem` takes the row itself.

A model earns its place when it owns something the record cannot: a binding, a bundled asset, formatting that depends on locale or user preference, or a join to app-side data. A screen input that holds two app assets and projects the Core request from them is not a twin.

Four questions settle where a member goes, in order:

1. **Is it a decision?** Which label, order or style, whether a thing is shown, and which slot a value lands in go in the Core row, named there (`subtitle`, `subtitle_extra`, `trailing`). If you are writing `switch row.kind` in an app, the row is missing a field.
2. **Is it a displayed number?** An approximate quantity is a `GemFormattedNumber`; an exact amount keeps its typed value as above.
3. **Is it an identity or a title the member cannot read through the row?** The field belongs on the Core row, not on a second thing the model holds.
4. **Is it a platform value?** A `Color`, an `Image`, a localized string goes on an extension in the app's [mapper files](#one-mapper-per-app-names-every-core-key-it-renders), never inline in the row model.

### Keep the crossings few

A record crosses by copy. Count calls and copied payloads, and measure the Rust work behind them on both platforms: iOS uses the C bridge and Android JNI.

- **Feature views do not call Core directly.** A body or composable can run repeatedly, so the model owns derivation. Do not put `remember` around a feature-level Core call as a substitute.
- **Batch list projections, and reuse the rows until their source changes.** Pass a bounded page to `transaction_rows(transactions)` in one call through the existing observed query or flow. A separate cache needs a measurement and a key of all inputs that affect the row.
- **Group and label day sections in one call.** `GemDayBoundaries::sections` in [`day_section.rs`](../core/gemstone/src/day_section.rs) takes the items' days and returns the sections with their `Today`, `Yesterday` or `Date` label. The app supplies days in the device's timezone and prints the dates.
- **Derive the view state; do not store it.** Android composes it with `combine(session, …) { … session.viewState(…) }` and iOS uses a computed property, because some inputs arrive from a database observation. A stored copy updated by hand goes stale when an input changes without a call site remembering.
- **Screen state is a `Record`**: it copies once and every read afterwards is free, where a `uniffi::Object` charges a crossing per property. Use an `Object` only when the state is large and read rarely, or when it owns something Rust-side. Screen state derives `PartialEq`, so a Rust test can assert it as one literal.

### Field types

- Big-integer atomic quantities are `GemBigInt` / `GemBigUint`, never `String`, which moves the parse and its failure behaviour to every call site. The bindings type them too (`core/gemstone/uniffi.toml`): Kotlin sees `java.math.BigInteger`, Swift sees `BigInt` / `BigUInt`, so an app never parses a Core value and never `.toString()`s one to hand it back. The only parses left on the apps are of generated models and database columns, which are strings by generation.
- Ids cross as their Core custom types (`core/gemstone/src/models/custom_types.rs`), never as a `String` parameter, for the same reason.
  iOS: `uniffi.toml` maps each id to its `Primitives` type and `typed_identifiers` in `remote_types.yml` passes it through the generated mappers and mocks, so Swift never parses an id Core produced.
  Android: receives the identifier string; its id types live in `:gemcore`, which depends on the `:gemstone` bindings module, so the bindings cannot name them.
  Expected: intentional until the Android id types sit below `:gemstone`.
- A count, a limit, an index or a digit count is `usize`, which reaches both apps as `Int` through the `GemInt` custom type, never `u32`, which arrives as `UInt32` in Swift and `UInt` in Kotlin and forces a conversion at every call site. Decimals, basis points and durations stay `u32`; where a place count is derived from decimals it converts once, on that line.
- `amount` is for `f64`. `value` is for big integers. Do not mix them.
- Full domain words, per the shared [naming rule](../skills/engineering-principles.md#clean-code-principles).

## 4. The store trait is the app's only persistence obligation

Core declares what it needs as a `#[uniffi::export(rust, foreign)]` async trait in `services/<feature>/store.rs`; each app implements it over its own database. Nothing else about the app's storage crosses the boundary. Apps may also implement narrow foreign ports for OS-only capabilities such as secure storage, notifications and sockets.

An adapter maps reads and writes and nothing more: **no rules or mapping implementation inline**. Non-trivial mapping lives in a mapper file beside the adapter (`StoreModels.kt`) or beside the row it reads (`DbNFT.kt`).

**Stores only write rows whose values differ.** A blanket write churns observers and hides real changes. Both adapters of a trait implement the same conflict, missing-row and changed-only write semantics; a platform difference there is a bug, not a rendering choice.

**The native store speaks primitives only.** `ios/Packages/Store` and `android/data/services/store` never reference Gemstone, and a Core store trait is implemented only in the adapter layer (`GemstoneServices`, `data/services/gemstone`). Core types stop at the adapter, which maps them to primitives or store-owned types (`AssetsQueryFilter`) and passes Core values in as parameters.

**Migrations fail loudly.** iOS `run()` only creates tables or recreates a cache; a column change belongs in `runChanges()`, which also runs on fresh installs, so each step checks what exists instead of `try?`. A cache of server data is dropped and recreated, not migrated. The Room version ships with its exported schema and a registered migration, and never falls back to a destructive migration.

### Choose the persistence owner

| What the service needs | Trait | Shape | iOS | Android |
| --- | --- | --- | --- | --- |
| rows in the database | one `Gem<Name>Store` per persistence owner ([example](../core/gemstone/src/services/price_alert/store.rs)) | database reads and writes use `async` where either platform requires it; only already-held in-memory point reads may be sync; every method returns `Result<_, GemServiceError>` | GRDB adapter under [`GemstoneServices/Sources/Stores/`](../ios/Packages/GemstoneServices/Sources/Stores/) | Room adapter under [`data/services/gemstone/.../stores`](../android/data/services/gemstone/src/main/kotlin/com/gemwallet/android/data/services/gemstone/stores/) |
| a value the user set | [`GemPreferencesStore`](../core/gemstone/src/services/preferences/store.rs) through `GemPreferencesService` | sync; `get` returns `Option<String>` and **cannot fail** | `GemstonePreferencesStore` over `UserDefaults` | `GemstonePreferencesStore` over `SharedPreferences` |
| the same, per wallet | `GemWalletPreferencesStore` through `GemWalletPreferencesService` | sync, keyed by `WalletId` | same file layout | same file layout |
| a secret | [`GemSecureStore`](../core/gemstone/src/services/preferences/store.rs) | sync; **every read can fail** | `GemstoneSecurePreferencesStore` over the Keychain; a key that signs for the user, `GemstoneEncryptedPreferencesStore` | `TinkGemPreferences` over Tink |
| something only the OS can do | a foreign trait of its own (`GemNotificationPermissions`, `GemStreamConnection`) | whatever the platform needs; a method the platform can fail returns `Result<_, GemServiceError>` | app class | app class |

An iOS Keychain item outlives the app, so a key that signs for the user, such as the Hyperliquid agent key, goes through `GemstoneEncryptedPreferencesStore`: each value is AES-GCM encrypted under one Keychain key and stored in Application Support, which iOS deletes with the app, and a value still in the Keychain moves there on its first read. The device key and the WalletConnect relay seed stay in the Keychain. Android's Tink files already go with the app.

Closely related rows such as contacts and their addresses may share a trait. Preferences use named `const` keys and typed accessors on the existing owner; apps never duplicate raw keys. Secure-store failures must propagate.

Store methods use `get_*` for reads, `is_*` for boolean reads, `set_*` for preferences, flags or sets, `save_*` for upserts, `add_*` for inserts that must not overwrite, `update_<items>(…, items, delete_ids)` for reconciliation, `delete_*` for removals and `clear*` for a whole scope.

### Atomic changes, concurrent publication and query contracts

Core computes a complete domain change; one feature-store operation commits related fields and rows in a native transaction. Moving policy out of an adapter must preserve its existing atomicity. A conditional update carries its condition or expected state into the write, so another writer cannot invalidate a Core pre-read. Use focused store operations and the existing transaction runners, not a generic unit-of-work framework.

Hiding and unpinning an asset is the example: [iOS](../ios/Packages/Store/Sources/Stores/BalanceStore.swift) and [Android](../android/data/services/store/src/main/kotlin/com/gemwallet/android/data/services/store/database/AssetsDao.kt) update both fields from one patch, never in separate calls. Address-name replacement stays conditional, and perpetual collateral clearing stays one transaction.

Atomicity of one batch does not order overlapping operations; the [balance publication contract](#publish-each-source-of-a-refresh-as-it-answers) does. Preserve explicit wallet and asset identity and independent requests; a global lock is not a default solution.

Observed queries stay native. Their product contract specifies wallet scope, inclusion, ordering, limits and missing rows, and paired tests through the real GRDB and Room adapters verify it (`BalanceStoreTests`, `BalancesDaoTest`). Do not solve query parity by copying an unbounded wallet across FFI and sorting it on every emission.

### A long list observes a growing window

A list that can hold hundreds of rows observes its first page and grows as the user scrolls. [`GemListWindow`](../core/gemstone/src/models/list.rs) holds the limit and its maximum; `on_end_reached(row_count)` adds `LIST_PAGE_SIZE` when the rows shown fill the limit, and returns the window unchanged when every stored row is already shown. The app keeps observing one query with that limit, so new and changed rows arrive as before and stable ids keep the scroll position. Activity, the asset screen and the perpetual screen use it, with `GemListWindow.transactions` on both apps.

The trigger is a row within `LIST_PREFETCH_ROWS` of the end: iOS `TransactionsList(onEndReached:)`, Android `LoadOnListEnd(listState)`. iOS grows the query with `ObservableQuery.setLimit`, which reads the larger window off the main thread and keeps the rows shown until it arrives; every other request change reads synchronously, so a screen that sets a request can read the value at once.

Rows come from the database only: a later page from Gem's server is written into the store and read by the same window, never shown from the response. The perpetual chart's trade markers do not read the list's rows, which depend on how far it has scrolled: [`GemCandleSession::markers_request`](../core/gemstone/src/services/perpetual/candles.rs) asks for the market's trades from the first loaded candle on, and for none before candles load.

### Publish each source of a refresh as it answers

[`GemBalanceService.update`](../core/gemstone/src/services/balance/mod.rs) asks every network for each balance kind (coin, stake, token, earn) concurrently and writes each answer as soon as it arrives, so the fastest shows first ([product/wallet.md](product/wallet.md)). A total read between two writes mixes newer and older values for that moment; the owner chose that over holding everything back for the slowest. The contract each app's observers rely on:

- **Each write is atomic.** Both adapters write a batch inside one database transaction, so an observed query never sees it half applied.
- **A source that fails holds nothing back, and leaves its rows as they were.** The other answers are still written, and the first failure in request order is returned after every request has finished. There is no "unknown" state: a total computed while one network is offline uses that network's older values.
- **The wallet is named, not implied.** Every write is keyed by the `WalletId` the refresh was asked for, so a response that lands after the user switched wallets never writes the one on screen.
- **Only rows whose values differ are written.** Updates fold onto the stored rows by kind, so a stake answer does not clear a coin's available balance.
- **Overlapping refreshes publish in order, one wallet at a time.** Each refresh takes a sequence number when its fetch starts and holds that wallet's publication lane for its read-fold-write, so concurrent answers cannot lose each other and a response older than one already applied for the same asset and kind is dropped. Other wallets and the price socket lane stay concurrent.

## 5. The app maps; it does not decide

### iOS

There is no app-side service wrapping a Core service. The view model holds its screen's Core service and calls it; each call is one line in, one mapping out: `details = await service.refresh(details: details)`.

Core → app mappings live in `GemstonePrimitives` as extensions. A mapping onto a feature-internal type stays in the feature, because `GemstonePrimitives` cannot import a feature module.

### Android

Commands and point reads call the generated service interface directly. An observed read is a query in `data/services/store/queries/`, the counterpart of an iOS `Store/Queries` type with the same name: one Room query that returns primitives, injected into the view model, which feeds each emission to the Core projection. A query selects and joins rows; it neither decides nor calls Core.

A **case** is an interface in `gemcore` `application/`, normally under `<area>/cases/`, implemented in `data/coordinators/<area>/` or the service adapter layer and bound by Hilt. It exists only for a platform port or Android-only state held in memory, never for a read or a forward; a new observed read is a query. The cases are:

| Case | Why it is not a query or a direct call |
|---|---|
| `PasswordStore`, `ShowSystemNotification`, `NotificationPermissionRequests`, `AuthRequester`, `PerpetualObserver`, `ObserveRefreshInterval` | platform ports |
| `ObservablePreferences`, `ObservableWalletPreferences` | the Android side of the iOS types with the same names |
| `SecurityPreferences` | authentication and the lock interval, implemented by `AppLockPreferences` apart from `UserConfig`, so preference readers never touch secure storage |
| `GetSupportTyping`, `ClearSupportTyping` | support typing state |
| `SyncAppUpdate`, `ObserveAppUpdateOffer`, `SkipAppUpdate` | the start-up update offer shared by the store prompt and the universal-APK banner |
| `GetPushEnabled`, `SwitchPushEnabled`, `RefreshPushEnabled`, `EnablePushForSupport`, `EnablePushForNewWallet`, `SetPushToken`, `RequestPushToken` | push state shared by Settings, support, new wallets and `FCM`, and the push token |
| `PairWalletConnect`, `SyncWalletConnectSessions`, `DisconnectWalletConnection`, `ApproveWalletConnection`, `ApproveWalletConnectAuthentication`, `RespondWalletConnectRequest` | drive `GemWalletConnectClient` over the relay socket, the counterpart of iOS `WalletConnectorService` |
| `GetTransactions`, `GetAllWallets`, `GetWalletAssets`, `GetActiveAssetsInfo`, `GetWalletHomeState` | rows shared by several screens or kept warm for the first frame, each reading the queries above |
| `GetSession`, `GetCurrentWalletId`, `GetCurrentCurrency`, `SetCurrentCurrency` | one eagerly shared `StateFlow` |
| `GetNftAssetDetails` | composes `NFTAssetQuery` with `GemNftService.ensure_asset` |
| `SendSupportMessage` | runs the delivery in the app's scope |

`SendSupportMessage` forwards to `GemSupportService` for a lifetime, not a rule: a cancelled Kotlin coroutine drops the Core call it awaits, so leaving the chat would strand the message as sending. Swift cannot cancel a Core call, so iOS needs no counterpart. `RespondWalletConnectRequest` and `ApproveWalletConnection` start their answer in `WalletConnectCoordinator`'s scope for the same reason: replacing a review screen must not drop an answer the user already gave, as iOS answers from `WalletConnectorService`.

A feature module depends on neither `:data:services:gemstone` nor `:data:coordinators` and holds no store; `just check-boundaries` rejects both. The store is the change trigger and Core is the decider: the app watches its own tables only because Core has no observation primitive.

### Navigation values are app types

A navigation stack matches a pushed value, or a route key, to its destination by exact type, and silently: a push with no destination for its type does nothing and still compiles. So the matched type is the app's own, never a generated record, whose type can change under a screen while the build stays green. Use a `Primitives` value when the destination already takes one (`DelegationValidator`, `AssetRoute(assetId)`), otherwise an app input that carries the payload (`ConfirmTransferInput`, `AmountInput`).

Map to it in the model rather than in the scene. Exercising the link is the only thing that proves a route.

Which screen is showing is the app's too: iOS pushes a `navigationDestination`, Android swaps an `AnimatedContent` over a page enum. What crosses is what each page needs (the gates, the validity, the resolved value), not which one is on screen.

### A view never names a Core type

Naming a Core type is not the test; deciding from one is. Feature views must not call Core, select localized wording from domain cases, or reconstruct domain decisions. Handing a Core row or screen record to a view that only renders it, and an exhaustive switch that gives each row key to its existing renderer, are what [§ 3](#3-return-one-record-that-answers-the-whole-question) asks for, so a type name alone is no reason for a wrapper.

Two leaks are common: a view that switches on a Core enum to pick localized text, and a child view that interprets a raw domain record. Move that into the model or its [mapper](#one-mapper-per-app-names-every-core-key-it-renders). To find them, search views for a `switch` or `when` over a Core type whose arms produce `Localized.` or `stringResource`:

```
rg -tkotlin -U 'when \([^)]*\)\s*\{[^}]*(stringResource|R\.string)' android/features --glob '**/presents/**'
```

and its Swift equivalent over `Sources/Scenes/` and `Sources/Views/`. The pattern also matches switches over app enums, which are fine.

### One mapper per app names every Core key it renders

Every Core value an app turns into a platform value goes into one of exactly two files per app. A new `SomeGemType+Module.swift` or a feature-level mapper is always the wrong answer:

| | iOS | Android |
|---|---|---|
| Core key → localized text | `PrimitivesComponents/Sources/Extensions/Gemstone+Localized.swift` | `ui/src/main/kotlin/.../ui/localization/GemstoneText.kt` |
| Core enum → colour, image, or other platform value | `PrimitivesComponents/Sources/Extensions/Gemstone+Style.swift` | `ui/src/main/kotlin/.../ui/style/GemstoneStyle.kt` |

Every feature already imports `PrimitivesComponents` or depends on `:ui`, so it reads the shared mapping. A feature that needs a second phrasing of a key, a tab title and a field label, adds it to that file under a different name. A service that turns a Core failure into an `Error` is not a presentation mapper and stays out of it (`Error+GemstonePrimitives.swift`).

Checks that hold this:

- `just check-mappers` fails on a variant the two localization files resolve to different English text and on any other file with one of those four names. It does not prove coverage: it sees a variant only while both mappers hold it.
- `just check-docs` checks every link in the guidance: the file, the heading and, when the label is a backticked name, the symbol.
- `just check-boundaries` is the structural gate. A rule joins it when a regex can decide it exactly and stays a review lead when it cannot. Rules are declared in `scripts/check-boundaries.toml`, so a new rule is a config entry unless no kind fits; one that lands before its last violation is fixed lists those files under `known` until they are.

Chain and asset icons come from Core: `ChainConfig.icon_chain` supplies the chain logo and [`asset_icon`](../core/gemstone/src/services/assets/icon.rs) chooses the asset image and badge. An EVM layer 2's native coin uses Ethereum's image only when it is ETH; the family alone does not decide its gas coin.

### A UI state class adds app facts to the view state; it never mirrors it

A Compose screen takes the Core view state as it is, as the fiat scene takes `GemFiatViewState`, and turns its keys into text and colour through the shared mappers. Declaring the same fields again in a `UIState`, or wrapping a record in a UI model, is a twin that has to be maintained in step.

A `UIState` class exists when the screen needs app facts beside Core's answer: `AmountUIState` holds the Core amount field, icon and extras with the app's own text and `ButtonState`. A view model that has to format text takes `@ApplicationContext` and calls the shared mapper. Tests assert what the screen shows (the message, whether it retries), not the Core phase behind it.

### A list row renders from one shared row model

Both apps draw a plain list row from one component model, `ListItemModel` in iOS `Components` and `android/ui`. It carries the finished title, title tag, extra line, trailing value with its extra line, leading image and info sheet, each with a style the view resolves to a font and colour. A sectioned screen returns `ListSection<T>` (an id, an optional title and the items), rendered by `ForEach` on iOS and `listSections` on Android.

The view model builds the model and the scene only renders it: `ListItemView(model:)` and `ListItem(model =, listPosition =)`. Never assemble a row in the body from separate values. Copy [`ContactsSceneViewModel`](../ios/Features/Contacts/Sources/ViewModels/ContactsSceneViewModel.swift) and [`ContactsViewModel`](../android/features/contacts/viewmodels/src/main/kotlin/com/gemwallet/android/features/contacts/viewmodels/ContactsViewModel.kt).

- A row that also acts carries the app action beside the model, and the scene reads the action, never the row key. A switch or a picker renders the same model with the control in the accessory slot.
- An address row carries its prepared display, copy and explorer link; feature scenes do not reconstruct shortening rules.
- The title is one line in regular body weight on both apps (iOS `.body`, Android `bodyLarge`) and the line under it wraps, unless the row sets `titleLineLimit` or `titleExtraLineLimit`. A heavier title belongs to a rich composite, never to the shared renderer.
- The model's `image` is the leading slot. A trailing image, such as the wallet icon beside a confirm value, is an accessory.
- When moving a row onto the model, follow its iOS twin (model, composite or `GemListRow` variant) and compare text styles, line limits and slots on a device before and after.
- A row that opens another screen ends with the chevron on both apps, rich rows included: iOS gets it from `NavigationLink` or `NavigationCustomLink`, Android draws `DataBadgeChevron` after the trailing value. A display-only or toggle row has none; a select-asset list follows its flow's `GemSelectRowAction`.
- The NFT list, fiat transaction row and curated asset list use title left, secondary value trailing and chevron last. iOS `ListItemModel.subtitle` names that trailing slot, not a second title line. The NFT verified badge belongs to the grid (`GemNftRow.is_verified`), not the list.
- Vector icons never reach a view model: Android carries `ListItemImage.Symbol` and resolves it to `AppIcons` in the image view.

The row primitives themselves (`PropertyItem`, `LinkItem`, `ListItem`) are what the model renders through, and developer screens keep inline rows. Rich rows with a semibold title, a badge, a status tag or a two-line trailing value stay composites on both apps. Reuse the pair:

| Rich row | iOS | Android |
|---|---|---|
| Asset | `ListAssetItemView` | `AssetListItem` |
| Recent asset | `RecentsSceneViewModel.listItem` | `AssetListItem` |
| Wallet | `WalletListItemView` | `WalletItem` |
| Chain | `ChainView` | `ChainItem` |
| NFT | `GridPosterView` | `NftListItem` |
| Transaction | `TransactionView` | `TransactionItem` |
| Delegation | `GemDelegationListRow.listItem` | `DelegationItem` |
| Validator | `ValidatorView` | `ValidatorItem` |
| Swap or fiat provider | `GemProviderRow` in `SelectableListViewModel` | `ProviderRowView` |
| Network | `ListItemImageView` with the chain image | `PropertyNetworkItem` |
| Balance | `AssetBalanceView` | `PropertyAssetBalanceItem` |

A toast is the same `ToastMessage(title, image)` on both apps. One whose screen closes (a Confirm result, a saved contact, a failed payment verification, a link from outside the app that cannot open) goes to the app-wide `ToastPresenter`, which the app root draws over every screen; a screen that stays open shows its own. What each toast says and where it shows is in [PRODUCT § Toasts](PRODUCT.md#toasts).

### Dispatch Core work that can block

A synchronous Core call such as `GemTransactionDetailsService.detailRows` can read store callbacks that block on Room, and UniFFI polls the Rust future on the calling thread, so without a dispatcher the read lands on main, where Room throws. Do not infer that a call is non-blocking because its FFI signature is async.

- **The coordinator dispatches; it does not leave that to its caller**: `withContext(Dispatchers.IO)` around a suspend call, `flowOn` after the operator that calls Core. Whether a Core method touches a store is Core's business and can change without the call site noticing.
- **A view model takes an injected `@IoDispatcher`** instead of naming the dispatcher, so a test can replace it ([Code Style](../android/skills/code-style.md)). [`TransactionViewModel`](../android/features/transactions/viewmodels/src/main/kotlin/com/gemwallet/android/features/transactions/viewmodels/TransactionViewModel.kt) is the example: two queries, one projection, `.flowOn(ioDispatcher)`.
- Cheap pure projections and synchronous in-memory or preference reads can stay on the calling thread.

## 6. Where derived domain answers live

The app uses Core's types. It does not declare a parallel record or enum of the same shape: that is two definitions of one thing, and every crossing pays for a two-way mapper.

Choose the home from ownership first, then decide how it crosses FFI:

| Question | Home | Example |
|---|---|---|
| A field the value already carries, but the generated shape lacks a common accessor | thin app mapping extension | `GemTransferData.asset` (Android) |
| A pure answer has one honest domain receiver; additional value arguments are allowed | method on the receiver | `GemBannerKey::identifier()`, `input.add_address(addresses)` |
| A pure rule has no honest receiver | private rule called by the owning service | `selectable_fee_assets(...)` |
| The answer requires I/O, stored dependencies or platform ports | method on the service that owns the flow | `GemPriceAlertService::set_auto_alert(...)` |
| An app value must be encoded into a Core case | app mapping extension | `toGem()` |

**Never add a free exported function or a service wrapper, stateless or not, for an answer already owned by one local Core type.** `GemTransferData` exports `input_asset()` and `title()`, so the apps ask the transfer rather than a service. A method that ignores `self` is the same mistake even on a service with real dependencies, which is why `add_address` sits on `GemContactAddressInput` and not on `GemContactEditorService`. Keep the owning service when the rule performs I/O, holds real dependencies, or combines inputs without a single honest receiver.

Do not manufacture a receiver by choosing the first parameter. The type is honest only when the answer is part of its meaning, the method uses `self`, and extra arguments are plain values rather than stores, clients or services. Prefer an inherent `impl Type` for a repository-owned type; do not create a one-method extension trait. Intrinsic structure belongs in the defining crate (`SimulationResult.asset_ids()`), while feature or product policy stays in Gemstone even when it consumes a primitives type.

### Which methods and models reach the apps

- **Export a receiver method only when an app calls it**, and only on a Gemstone-local record or enum. `just generate-models` does not generate methods of a primitives model, and a type declared through `#[uniffi::remote]` is defined elsewhere, so it takes no inherent receiver: use a private rule or an adapter.
- **When mobile needs behavior that cannot cross on its honest receiver, fold the answer into an existing aggregate operation.** The confirm and WalletConnect loads call `SimulationResult.asset_ids()` themselves, so no app needs it. A standalone pure projection joins an existing cohesive adapter such as `PriceAlertFormatter`, or is a [function of the value it projects](#a-row-is-projected-from-its-value-never-fetched-from-a-service) such as `swap_quote_summary`; it never goes on an I/O service whose dependencies it ignores, or on a new one-method object.
- **A stateless exported object is acceptable only as a cohesive FFI codec or formatter**, named for that role and with no I/O dependencies.
- **`#[uniffi::export]` on an `impl` exports every function in the block, whatever its Rust visibility.** Put only intended FFI methods there and move helpers to a separate `impl` with the narrowest visibility. Derive `uniffi::Record` or `uniffi::Enum` only for types that cross. After changing an exported member or type, regenerate bindings and build both apps.
- **The generated mapper crashing on an unknown `Chain` or `Currency` is intended.** The app's enum and Core's come from the same build, so a mismatch reports a broken generation. The one other path is a downgrade reading a newer build's store, which is not a supported install path.
- **Use tolerant entry decoding only where the payload contract permits skipping independent entries**, as the price stream does with `deserialize_known_entries`. Transaction, wallet recovery and authorization payloads must remain complete and fail closed under the [security contract](../skills/security.md).
- **A store read that both apps compose is a generated model once every atomic value stays typed.** `AssetData` is the example: its `Balance` fields are `serialized_as = "BigIntValue"`, both adapters fill it, and Core's inputs take it as it is, so neither app keeps a twin. A composite that would reach the apps as text to parse stays app-side until the generator keeps it numeric.
- **A generated mapper names its direction**: `toPrimitives()` reads a Core value into the app's type, `toGem()` sends one back. A mapper between two app types keeps `map()`.

`core/bin/generate/remote_types.yml` lists what `just generate-models` maps:

| Section | What it generates |
|---|---|
| `remote` | `#[uniffi::remote]` and structural mappers on both apps |
| `codes` | string-backed enums that cross as their code: `Primitives.X(core:)` / `.rawValue` on iOS, `toX()` / `toGem()` on Android |
| `identifiers` | names the hand-written id parsers the record mappers call: `X(core:)` / `.identifier` on iOS, `X(identifier)` / `toIdentifier()` on Android |
| `mocks` | one test mock per type on both apps ([rules](../skills/cross-platform-awareness.md#generated-mocks)) |
| `records` | `toRecord(keys)` and `to<Model>()` between a model and its store record, with the spec's `keys`, `fields`, `flatten`, `defaults` and `write_only` |

A record field outside those needs a default in its declaration, and a mapping with real logic stays hand-written beside its record.

Before adding a `remote` type, verify that the generator can represent its full shape and inspect both generated mappers. It handles fieldless enums, data-carrying enums whose variants carry at most one unnamed payload, and records of scalars, `DateTime<Utc>`, other remote types, codes or identifiers, plain or in `Option` / `Vec`. A `#[model(skip)]` field travels Core → app only. A type an app never looks inside does not need a model: pass the wire text and let Core own the format. Never add a second app-side model or copy policy to avoid a gap in the generator; close the gap.

### Identifiers and structural records at the boundary

`Account`, `Wallet`, `SimulationResult`, `Delegation`, `StakeType` and `RedelegateData` cross as structural remote records; use their generated mappers and do not serialize a structural record just to cross FFI. `GemJsonValue` remains a JSON string custom type.

Rust signatures use domain types (`WalletId`, `AssetId`, `Chain`, `Currency`), never bare strings. The generated representation differs: `Currency` is a remote enum, `Chain` crosses as its string code, and identifiers cross as their stored strings, which match native database storage. Map at the boundary with the generated conversions. The [Android id limit](#field-types) explains why only Swift names the app's id types.

## 7. At most one Core service; observed reads are queries

A view model holds **at most one** Core service, named `service` and **`private`**; one that only renders values from a record, such as `NetworkFeeSceneViewModel`, holds none. iOS takes `any GemFooServiceProtocol`, Android the generated `GemFooServiceInterface`. Beside it may sit:

- **The queries the screen observes.** iOS holds `ObservableQuery<Query>` over GRDB `ValueObservation`, with `BindableQuery` as the database-injection seam; Android injects a query returning a Room `Flow`. Neither is a second business owner.
- **Session and preference observation ports**: on Android `GetSession`, `GetCurrentWalletId`, `GetCurrentCurrency` and `ObservablePreferences`; on iOS `ObservablePreferences` and the current wallet passed down from `RootSceneViewModel`.
- **Explicit platform ports** such as a signer, an observation source or a navigation builder, which do not decide shared product behavior.

A store is not one of those ports: a view model that holds one has reached past the Core service, usually for an operation that then exists on one platform only. The developer screen's clear actions are `GemDeveloperStore` operations its service exports, so both apps offer them.

**A second service is never the way to reach a value the screen renders.** When a view model needs an answer its service does not hold, the fix is one of three, in order:

1. The answer is a pure projection and becomes a [function of the value it projects](#a-row-is-projected-from-its-value-never-fetched-from-a-service).
2. The screen's own service or session already receives the input and returns the answer with the rest of its view state. A one-line forward on the owning service is not a duplicate reader: the preferences service keeps the `show_perpetuals` rule, and the asset selection, perpetual and portfolio services each forward it to their screens.
3. The screen was drawn around the wrong service.

Having the composition root call the other service and pass the result in is the same coupling.

Reuse the owning domain service when it already answers the screen: the contacts list holds `GemContactService`. Add a screen-level service only when it composes collaborators or returns a cohesive screen result, and name it for the screen it backs, never `Scene` or `Facade`: [`GemContactEditorService`](../core/gemstone/src/services/contact/mod.rs) composes contacts and payments for the add-and-edit screen. A service, or an Android case, that only forwards calls is debt: delete it and call the owner.

A sheet belongs to the screen that presents it and shares that screen's service. A screen you navigate to is a different screen with its own.

### Direct service calls and observed reads

The view model calls its injected service directly for commands and point reads, and observes stored rows through a query ([price alerts](#worked-example-price-alerts)).

A class implementing a Core store or platform trait is an adapter. A class that merely re-exposes Core calls is a redundant wrapper. Feature packages never read app-level environment service keys.

For a real platform-only concern, iOS uses a feature service in `Features/<Feature>/Sources/Services/`, constructed by the app and injected; Android uses a [case](#android). Neither bypasses a Core persistence owner.

### Composition services are reached through the screen service

`GemExplorerService`, `GemDeeplinkService`, `GemSwapService`, `GemAssetConfigService` and `GemPriceService` are composition services: screen services hold them, and a screen reads their answers through its own service. The asset screen's share link, token link and swap pair ride in its `GemAssetDetails` record, and the confirm sheet's acquire flow in its `GemInfoAction::Acquire`. Never add a second route to the same answer through a coordinator or a `CompositionLocal`.

On Android a composition service reaches the Compose tree only at the root: `rememberWalletNavigationState` reads `LocalDeeplinkService` and `LocalNavigationService` once and hands them to `WalletNavigator` as parameters. The Hilt module binds both the concrete class, which Core constructors need, and the generated interface, which view models and coordinators take.

### A service never hands out another service

A service method that returns another service gives the caller a dependency it was not handed. Every service is constructed in the composition root and injected.

A **shared component** takes the Core service it needs by its own protocol: `AddressInputViewModel` and `NameRecordViewModel` take `any GemNameServiceProtocol` (`GemNameServiceInterface` on Android), and the parent view model receives that `nameService` as a plain constructor dependency beside its `service` and passes it down. The screen service does not forward name methods, and the parent declares no protocol intersection or builder closure to reach it: both hide a second dependency inside the first. `SelectableListViewModel(networks:)` reads the dependency-free `GemChainService.shared` itself ([the fieldless exception](#8-services-are-injected-never-constructed-at-a-call-site)).

### The parent vends the child model, the view never reaches in

The view asks the parent for a model, `ContactAddressEditorScene(model: model.addressModel(mode: mode))`, and never assembles the child from the parent's internals. Where the child is a different screen with its own service, the parent cannot build it, so the app passes the builder in: `ViewModelFactory.contactsScene` hands `ContactsSceneViewModel` its `contactEditorScene`. On Android one Hilt view model owns both pages of the same screen and the composable switches on the page it reports.

The same applies to state: name the decision on the model (`rowAction`) so the view switches on the answer, not on a `mode` that then cannot be private.

### Depend on the generated abstraction, not the concrete object

An unstubbed method on a mocked concrete UniFFI object can reach a native handle the mock does not have. iOS consumers (view models, components, validators) take `any GemFooServiceProtocol`; Android consumers take the generated interface bound in the Hilt module. Only the composition root (`ServicesFactory`, `ViewModelFactory`, the Hilt modules) holds the concrete type, because a UniFFI constructor needs it.

## 8. Services are injected, never constructed at a call site

A `GemFooService()` in a field initialiser or at file scope is a second instance the graph does not know about. `just check-boundaries` reads which services Core declares with no fields and holds every other one to the composition roots below.

- **iOS owners** (a service with a store, a client, a stream, or anything the app needs from launch) are registered in `ServicesFactory`, exposed through an `@Entry` in `ios/Gem/Types/Environment.swift`, and passed into the view model.
- **iOS screen services** (`GemAssetDetailsService`, `GemChartService`, `GemTransactionDetailsService`, `GemWalletHomeService`) only compose owners for one screen, so `ViewModelFactory.xxxScene(...)` builds them with the view model. They are never a field of `AppResolver.Services` and never an `@Entry`: that constructs them on every launch and hands views a composition detail.
- **Android** services are provided in a Hilt module and injected. Hilt scope and the requesting graph determine lifetime; `@Provides` alone guarantees neither screen scope nor deferred startup. Stateless composition may be shared. Mutable per-screen state belongs to a screen-lifetime instance or operation object such as `GemConfirmation`, never an app singleton.
- **A `CompositionLocal` provided at `MainActivity`** (`LocalChainService`) carries only the dependency-free config services. A feature composable never reads a screen service from one, and a non-`@Composable` helper takes an explicit parameter.
- **A value type or a namespace of statics** takes the service as a method parameter only when the answer requires that service's dependencies; otherwise the answer stays on the receiver (§ 6).

Two exceptions, never extended to a service, store, client or a type whose behavior can cross on its honest receiver:

- **Dependency-free FFI adapters** such as `PriceAlertFormatter` may be constructed locally.
- **Fieldless rule objects** (`GemAssetConfigService`, `GemConnectionService`, `GemChainService`) may be a module-level lazy instance on Android or a `.shared` accessor in iOS `Config.swift`, only for top-level extensions on a primitive (`Chain.asset()`, `AssetId.icon()`) and leaf value models a view builds from a value. A caller that already has a view model asks its service, a flow parent never reaches for one to hand to a child, and a composable [may not call it from its body](#keep-the-crossings-few).

**The keystore is the one dependency a composition root does not pass around.** `GemKeystore` unlocks a wallet's secrets given a password, so an app that holds one can sign without the service that decides whether signing is allowed. Each platform's keystore layer ([`GemstoneServices`](../ios/Packages/GemstoneServices) on iOS, [`data:services:gemstone`](../android/data/services/gemstone) on Android) builds the four services that need it (`GemWalletService`, `GemConfirmTransferService`, `GemSignMessageService`, `GemAuthService`) and hands out those, never the keystore. On iOS they come from [`LocalKeystore+Services.swift`](../ios/Packages/GemstoneServices/Sources/Keystore/LocalKeystore+Services.swift) and `gemKeystore` is `package`, so `ios/Gem` cannot name it; on Android they come from [`KeystoreModule`](../android/data/services/gemstone/src/main/kotlin/com/gemwallet/android/data/services/gemstone/di/KeystoreModule.kt), the only module that injects the Hilt binding. `just check-boundaries` rejects a `GemKeystore` outside those two layers.

## 9. Errors

Use the shared [`GemServiceError`](../core/gemstone/src/services/error.rs) for ordinary API, store and service failures. Propagate required failures as typed errors or through the existing step-failure mechanism; only an explicit subsystem policy permits a fallback. Add a feature error enum in `error.rs` only when the app needs structured domain data to render or branch without parsing a message, as `GemConfirmError::ScanMemoRequired { symbol }` does.

When a lower-level error has a canonical feature-level mapping, implement `From` once in `error.rs` and use `?`. Use `map_err` only when the call site adds context or deliberately selects a non-default category, such as `Record`, or when a named mapper preserves structured `Offline`/`Network` gateway cases.

The app **localizes Core's error directly**. A parallel app-side enum re-derives data Core already carries, and drifts.

### A command names its commit and recovery behavior

State what has been saved when a later step fails, whether the action can be retried, and how reconciliation repairs partial progress. Preserve intentional local-first behavior. A matching preference or unchanged row must not skip an unfinished required effect. Return existing structured outcomes or step failures where available; keep successful work and expose required failures consistently.

- **Wallet price requests use USD.** `GemPriceService` applies the selected fiat rate once and preserves the USD price for later conversion; never pass server-converted prices into that path.
- **[Price updates](../core/gemstone/src/services/price/mod.rs) commit a stream tick in one `GemPriceStore.save_rates_and_prices` transaction**: rates, repricing and prices together, so screens observe one change per tick, and a failed write rolls the whole tick back so an identical-rate retry still applies.
- **[Price-alert commands](../core/gemstone/src/services/price_alert/mod.rs) write locally first**; an API refusal rolls the added or deleted row back. Turning alerts on, by the switch or by adding an alert, asks for notification permission every time, even when the preference is already on, and writes through `GemDeviceService::set_price_alerts_enabled`, which syncs the device at once. A sync that fails leaves the preference for the next device sync. Add a durable queue only if a later recovery requirement needs it.

Cancellation after an irreversible effect does not prove that the effect did not happen. Security exceptions, including scanner fail-open, remain explicit subsystem policy rather than incidental error handling.

### An error crosses to the app as a display, not as itself

Cases an error enum distinguishes for control flow are rarely the cases a screen distinguishes. When the two differ, give the error a `display()` returning a presentation enum and let every app switch on that, as `GemConfirmError::display` does in [`confirm/error.rs`](../core/gemstone/src/services/confirm/error.rs). Variants that read the same to a user merge, and a payload the screen never shows does not reach the app.

Answer per-variant questions in Core too, such as whether a case has a detail sheet. A case whose sentence its detail sheet also prints carries that sheet's `GemInfoDescription`, built by the same Core function, so each app maps the sentence once. `GemAmountError::display` also decides whether an error is shown: zero amount is silent on both apps, and an asset is named `Name (SYMBOL)` unless its name already equals its symbol.

## 10. Tests

| Layer | What it tests | Where |
|---|---|---|
| Core | the pure rule or intrinsic receiver behavior | owning module, usually `rules.rs`; beside the type for intrinsic behavior |
| iOS | the mapping Core → app types | feature tests, substituting an I/O screen service when needed |
| Android | the wiring: that the case passes Core's answer through | module unit tests, substituting the case or service interface |

Test each domain rule at its Core owner. App tests verify mapping, wiring, navigation and real adapter contracts. Delete an app test when it only restates the same rule through a mock, not merely because a Core change could make it fail.

**Core doubles live in a testkit.** A double for a store or a port lives in the owning folder's `testkit.rs`, named after the trait it implements (`MemoryPreferencesStore`, `TestWalletConnectSigner`), so a service test composes the doubles of every folder it depends on. Cross-cutting doubles (`TestAlienProvider`) live in `gemstone/src/testkit.rs`. A double that probes one behavior of one test (a store that counts writes or delays a read) stays inline.

**A test never hand-rolls a double a testkit already ships.** A test-local `struct` that implements `Client`, `Target` or a store trait asserts the stand-in rather than the path the app takes. Drive the real request through `MockClient` in [`gem_client::testkit`](../core/crates/gem_client/src/testkit.rs) or `mock_jsonrpc_client`; `MockClient` encodes the body exactly as the real clients do. The broadcast test in [`gem_algorand/src/rpc/client.rs`](../core/crates/gem_algorand/src/rpc/client.rs) is the example.

**Reusable mocks live beside their types**: `Type::mock()` in Core, `static func mock` in the iOS `TestKit`, `mockType()` in Android `testFixtures`. Literal inputs and one-off overrides stay in the test. Placement and naming: [Core tests](../core/skills/tests.md#testkit-mocks), [iOS testing](../ios/skills/testing.md#mocks), [Android testing](../android/skills/testing.md#shared-testkit). A mock's defaults are the usual case; one that fails by default becomes a trap the moment another method depends on it.

### Do not test the same rule twice through a thicker stack

An app test that stands up a real Core service over a real store and asserts Core's decision is a second copy of a Core test. At that seam test the **store adapter**: write rows, read them back and assert the columns, not which value Core chose to write.

- **Never mock a dependency-free constructible service** (`GemChainService`, `GemAssetConfigService`). Construct the real one. An app test may substitute an I/O screen service to test mapping or state; the returned Core answer is then a stated premise, not a rule assertion.
- **Never fabricate I/O to reach a rule.** Instead of an offline provider, in-memory stores and empty rows for a rule that uses none of them, pass the answer in from the caller, or mock the service and state the premise.

For consistency changes, deterministically delay or fail the relevant step and assert request applicability, ordering, partial progress and retry. Paired native tests must exercise actual GRDB and Room transactions for rollback, conditional conflicts, wallet scoping and observer-visible batches; a fake DAO cannot prove atomicity.

## 11. Landing a change

Follow [Task Workflow](../skills/task-workflow.md) and the [Quality Checks closing matrix](../skills/quality-checks.md#closing-matrix). Implement shared behavior in Core, regenerate when its mobile contract changes, then wire both apps. Internal Core changes do not require regeneration.

A migration is complete when the replaced app logic, forwarding wrappers and obsolete exports are removed, meaningful tests follow their owners, and the applicable checks pass. Search both apps, extensions, nested fields and tests before deleting an export. Delete completed items from [TODO.md](TODO.md) in the implementing commit; commit or publish only when authorized.

### When the platforms disagree

Check the documented contract, callers, and tests: a difference may be intentional, or a test may pin a bug. Explain the evidence for the shared behavior before changing it, and ask only when the product decision remains unresolved.

## 12. A client's requests are one enum; the client only sends

**REST clients own a request target; JSON-RPC clients own a request enum.** The enum is a § 1 rule for a request: inputs in, wire format out, no transport, no secret, no clock. Copy the [TronGrid target](../core/crates/gem_tron/src/rpc/trongrid/target.rs) and [client](../core/crates/gem_tron/src/rpc/trongrid/client.rs) for REST (`FooTarget` in `rpc/target.rs`) and [`SolanaRpc`](../core/crates/gem_solana/src/jsonrpc.rs) for JSON-RPC (`FooRpc` in `jsonrpc.rs`, method constants in `method.rs`).

- **The target** implements `gem_client::Target`: `path()`, `headers()` when a request carries one, and `content_type()` when a body is not JSON. Variant fields are named: `GetAccount(String)` does not say what the string is. No path or query string is a `const`; `path()` builds every one.
- **The client** owns the transport, the credentials, the clock, the signature, the envelope and the pagination loop. A method is `self.client.get(target).await` or `self.client.post(target, &body).await`, as in [`AptosClient`](../core/crates/gem_aptos/src/rpc/client.rs). Do not add a forwarding `send` helper, a body enum or a second dispatch over GET/POST variants.
- **A private helper exists only for shared work**: credentials (`TronGridClient::send`), a 404 that is a value (`StellarClient::get_or_not_found`), an envelope (`SnsClient::get_result`).

| Case | Shape | Reference |
|---|---|---|
| Path parameter | `format!` in `path()`. A chain or network segment is a field the target reads; a chain-to-slug map is a pure `fn` with its own test | `TronGridTarget`, `alchemy_url` |
| Query string | Part of `path()`; a transport only ever sees a path. One or two fixed parameters are a `format!`; more, or any optional one, is a flat `Serialize` struct rendered by `build_path_with_query` (`None` omitted, values encoded, a slice of pairs for a repeated key). A client without a target yet calls `client.get(path).query(&query)`, which renders the same way | `GemApiTarget`, `CoinMarketsQuery` |
| Optional parameter | An `Option` field of the query struct, never a second variant | `TransactionsQuery` |
| Method and body | The method calls `post(target, &body)` with the body it has; a POST variant carries nothing the path does not need. `Client` speaks GET and POST; the device client builds `gem_jsonrpc::Target` with `method()`, `body()` and a signed header for PUT and DELETE. A host that multiplexes on the body (HyperCore `/info`, Cardano GraphQL) has a constant path and a variant per query | `AptosClient::submit_transaction`, `GemDeviceApiTarget` |
| Raw body | `String` for `text/plain` and form-urlencoded, `Vec<u8>` for binary; the content type from the target's `content_type()`, always a `ContentType` variant, never a `Content-Type` string in `headers()`. The default is `application/json` | Bitcoin `sendtx`, Algorand, `SendSupportImage` |
| Credentials | `fn headers(&self)` on the client, empty when the key is blank (`Option<String>` decided once at construction), passed as `.headers(self.headers())`; a key the host wants in the query is appended by `send` the same way. Transport default headers are backend-only: `RpcClient` has none | `JupiterClient`, Blockscout `apikey` |
| Request header | On the target: API version, idempotency key | TON emulate |
| Signature | A pure `fn` in `auth.rs` over method, path, body, timestamp and nonce; the client reads the clock and merges the result last. A refreshed token sits behind an injected port | `okx::auth::sign`, `build_device_auth_header` |
| Envelope | Unwrapped once in a private helper; a typed error body through `get_or_error::<_, ErrorResponse>`; a 404 that means "none" is a value (§ 3) | SNS `Response`, Mayan `get_or_error`, Stellar `AccountResult` |
| Pagination | The cursor on the variant, the page size a `const`, the loop in the client with a page cap and a repeated-cursor guard; the loop takes a closure that builds the page's variant | `get_transaction_pages` |
| JSON-RPC | `ToJsonRpcRequest` with constants from `method.rs` and typed parameter enums beside it; `requests` then `take_all`; the same enum posted to a path when a REST host has an RPC route | `SolanaRpc`, `EthereumRpc`, Chainflip broker |
| Construction | `new(client, key)` with `C: Client` already pointed at the host. Never `ReqwestClient::request` from a client: it bypasses `Client` and never works on the apps | `TronGridClient` |

**Tests.** A client test over `MockClient` or `mock_jsonrpc_client` asserts behaviour the wire shape does not show: an envelope's failure branch, the paths a pagination loop produced, the body and content type of a broadcast, a merged credential header. Do not test `path()` by copying its implementation into the expectation. A wire-contract regression test uses an independently specified request and exercises the real client through its mock transport.

**Redirects.** Backend clients are built from `gem_reqwest::builder()`, which follows no redirects, so a provider key never travels to another host. A client opts in at its own construction only when its upstream is known to redirect.

**Deliberate exceptions.** Two things stay on raw `reqwest` because they are not REST clients: the off-chain NFT metadata fetch (an arbitrary HTTPS URL read under a byte cap) and the egress node health probe (only the status matters). The OKX client sends the string it signed rather than a target, and `gem_reqwest`'s `NativeProvider` is the transport itself.

## 13. Shapes that were tried and reverted

These decisions explain the contracts above; they are not a migration checklist. Follow current subsystem and security contracts when an example here differs. Repo-wide build and tooling choices are in [§ 14](#14-repo-wide-choices-that-are-not-obvious-from-the-code).

### Services and wrappers

- **Forwarding-only services** added dependencies without owning behavior. Use the [ownership matrix](#6-where-derived-domain-answers-live); a member-count rule does not justify a new service.
- **A shared child view cannot depend on whichever Core service its parent holds.** Making generated protocols inherit an app protocol, or hiding the service in closures, does not solve ownership: the parent computes the answer and passes values to a dependency-free child.
- **When services form a cycle, separate the responsibilities that caused it.** Node latency state, user node preferences and chain configuration are three owners; passing one service through another or exposing its store preserves the cycle.

### Records and inputs

- **Returning ingredients** made each app derive transaction headers, stake actions and reward totals. [Screen records](#3-return-one-record-that-answers-the-whole-question) return those decisions together.
- **Pass a domain record when it already owns the needed fields.** Breaking a delegation into chain, provider, state and rewards makes callers supply inconsistent constants, and a subset balance record adds a mapper on both apps for each new rule.
- **Input parsing must preserve the source's meaning.** A coarse success flag, or rounding before checking precision, discards what the next layer needs ([number parsing](#number-parsing-human-input-vs-machine-strings)).

### Rows and numbers

- **Independent row composition** drifted in titles, units, badges and selected values. The [row](#a-list-row-is-a-record-of-choices) and [number](#a-number-crosses-as-a-value-and-a-style-never-as-a-string-or-a-callback) contracts keep those choices in Core.
- **A default argument that supplies an app's own answer hides it from review.** Make the parameter required, so the compiler lists the places that were deciding on their own.
- **Count the copies before adding one.** Two app-side duplicates often have a third inside a Core crate. Search the workspace and make the existing owner answer.

### State and lifecycle

- **Shared mutable screen state** caused lifetime conflicts. Follow the [construction contract](#8-services-are-injected-never-constructed-at-a-call-site); a retained confirmation belongs to its operation.
- **Moving a store behind Core must preserve write order and failure behavior.** Price alerts write locally before pushing to the API; reversing those steps delays the UI and loses the local update on a network failure.
- **Wallet creation, import, rename, deletion and switching have lifecycle effects beyond a database write.** `GemWalletService::import_wallet` defines the required setup and activation order once. Do not split required setup between independent observers or declare an import successful before its required work completes.
- **Operations on the current wallet read the Core session through their owning service.** A nullable wallet passed through every call site causes silent early returns. Keep explicit wallet identifiers for operations that intentionally target a different wallet.

### Async work and SDKs

- **Core futures progress only while awaited; Gemstone has no async runtime.** Confirmation broadcasts, stores the pending transaction and returns its hashes, and the `GemTransactionStatusService` port schedules `GemTransactionStateService::track` off-thread, because awaiting that poll would keep confirmation spinning until finality.
- **The app translates SDK events and forwards them; Core owns authorization, chain and account selection, routing and replies.** Platform ports stay for secure storage, authentication, observation and navigation, and removing a dependency must not remove an auth gate.
- **Signing is not a port.** `GemConfirmTransferService` reads the keystore password once per submit and signs every message and transaction of that submit itself, so a second signature (a swap's Permit2 permit) is added under the same read instead of a second prompt.

### Transfers and signing

- **Apps carry Core-built transfer and action records** instead of reconstructing them between screens, which grows app-specific switches for accounts, recipient fields, direction, max flags and amounts.
- **The signer's convention must be explicit and tested.** HyperCore reduce orders interpret direction as the position direction; flipping it builds the wrong reduce-only side. Compare the signer and its vectors before resolving an app disagreement. Simplifying a record must preserve every transaction-critical input.
- **Quote order is a policy, not a sort.** `swapper::ranking::rank_quotes` orders by output, drops quotes far below the best, then applies each `QuotePreference` from `config::quote_preferences()` in order: named providers, and for a max swap of a native coin a quote that leaves nothing behind, each moved to the front only within its tolerance of the best output. A new preference is a variant with its own rule and test.

A swap's confirm data is owned by the confirm screen, not carried as final; all of it lives in [`services/confirm/swap.rs`](../core/gemstone/src/services/confirm/swap.rs), and `transfer.rs` keeps the generic submit:

- **The Swap tap builds the data once without any signature**, only so a complete `GemTransferData` crosses. It counts as quoted when Confirm opened; once Confirm asks the provider itself, it keeps the answer and its time as a `ConfirmSwapQuote`.
- **`GemConfirmation::load` asks the chosen provider again** through `GemSwapService::requote` when the quote is older than `SwapProviderMode::quote_lifetime` (one minute on-chain, five minutes across chains, because a cross-chain build allocates a deposit) or, once, when a Permit2 permit is pending and no quote is held to rebuild with. A re-quote sends the transfer's value as it is, because the first quote already applied any fee reserve.
- **`submit` signs the data the load produced**, because a deposit-address provider allocates a new destination on every build and the load is what the scan and the fee saw. Only a pending permit makes it sign the permit and rebuild from the held quote through `GemSwapService::transfer_with_permit`. A pending permit rides in `SwapQuoteData::permit2`, and the EVM load takes the provider's gas limit for it, as for a pending approval, because unsigned calldata cannot be estimated.
- **A max swap of a native coin has one answer per provider, `Swapper::amount_mode`, and it must match the data the provider builds**: `Flexible` for a deposit any amount can fill, `Fixed` for a contract call that spends exactly the quoted value, whose quote keeps the chain's fee reserve back (`value_after_fee_reserve`). A `Flexible` contract provider (the HyperCore bridge) quotes the full balance and is fitted at Confirm like any `Flexible` max.
- **A swap by deposit loads its fee and signs as a plain transfer** (`swap_deposit_as_transfer`), so Max behaves exactly like Send.
- **Confirm fits a max swap that pays its own fee** to the spendable balance less the fee and reserve (`max_swap_fit`) and re-quotes at that value with `GemSwapService::requote_at`. Whether it may is the provider's answer, `GemSwapper::leaves_no_dust`, never the shape of the data: every `Flexible` provider, because one that holds the swap to a minimum output (THORChain's memo limit) refunds it when that minimum was quoted for the full balance, and a `Fixed` one only where the network fee is the whole cost (`max_amount_spends_all_but_fee`). Elsewhere the reserve stays, because the network charges rent or forwarding the fee does not show.
- **The fitted transfer is loaded again like the first one**, so the scan, the memo check and the fee see the data that is signed, including a new deposit address. A held quote is fitted once; after that a fee move fits it again only when the amount no longer fits, so a cross-network provider is not asked for a new deposit on every refresh.
- **When the provider refuses the fitted amount as below a minimum above that amount**, the minimum is written into the held quote's `min_from_value`, so the amount check's `BelowSwapMinimum` shows it. Any other refusal fails the load rather than keep data quoted for another amount.
- **The confirm header's pay leg shows the amount the fee load settled on**, so a deposit swap shows what leaves the wallet.

### Removing a Core export

- **Check callers on both apps first**, including extension wrappers and implicit receiver calls, and match the receiver when methods share a name; then follow [no trivial exports](#no-trivial-exports). Platform ports implemented by the apps are different: Core is their caller.
- **`Gem` names the records, enums and services Gemstone declares for the apps.** A domain type the apps receive through `#[uniffi::remote]` keeps its own name (`TransferAmount`, `SignerError`); reuse it instead of a `Gem` alias or a field-for-field copy.
- **Do not expose an API solely so a mock can reconstruct the production result.** Use the existing [typed field transport](#field-types) and [generation contract](#which-methods-and-models-reach-the-apps) when removing redundant wrappers.

### Tests

App tests that mocked the decision could pass while Core was wrong. Follow [§ 10](#10-tests); test ordering when it is the contract, not merely an implementation detail.

## 14. Repo-wide choices that are not obvious from the code

Understand the reason before changing one of these. Code-style exceptions belong in the platform skills.

### Gemstone is bundled locally

Gemstone is built and bundled from source rather than fetched as a prebuilt package, so the apps always link against the exact Core revision in the repo.

### iOS has three Gemstone packages, one per layer

Android has the same three layers:

| Layer | iOS | Android | Depends on |
|---|---|---|---|
| Generated UniFFI bindings | `Gemstone` (generated `Gemstone.swift`) | `:gemstone` | nothing app-side |
| Core ↔ app mappings, formatters, conveniences on the generated service protocols | `GemstonePrimitives` | `gemcore` | bindings + `Primitives` |
| Adapters: Core store traits over the native store, keystore and signer, device, push, gateway, stream observers | `GemstoneServices` | `data/services/gemstone` | mappings + `Store`, `Keychain`, `SystemServices`, `NativeProviderService` |

They stay separate: folding the mappings into the adapters would make every screen depend on the keystore, the store and the network, and hand-written code does not belong beside the regenerated bindings. From the adapter layer a feature takes only the observation ports (`ObservablePreferences`, `PerpetualObservable`, `ObservableSupportTyping`, `BiometryAuthenticatable`), and the store adapters are built only in `ServicesFactory`.

### Generated models + UniFFI for code generation

`just generate-models` writes the Swift and Kotlin models for the primitives types that derive `Model` (`core/bin/generate/src/models.rs`), pure data the apps store and pass around; UniFFI generates the full FFI bridge (functions, callbacks, async). Both run from `just generate`. Do not consolidate them.

### Android distribution channels come from one matrix

`android/gradle/channels.gradle.kts` defines every channel (google, universal, solana, emerald, fdroid) and what each one links or sets: the push module (FCM or stub), the review module (Google or stub), ProGuard rules, update URL, and ABIs. Channels exist to satisfy different store and partnership constraints, so do not remove one or assume Google-only distribution.

`selectChannel()` resolves the active channel once per Gradle invocation: `-Pchannel=<name>` first, then an `assemble<Channel>`/`bundle<Channel>` task name, then `google`. `fdroid` is the only channel that drops Firebase and Google services, and it is always built alone with `-Pchannel=fdroid` (`android/reproducible/fdroid/build.sh`). Add or change a channel by editing the matrix only. Do not reintroduce `System.getenv` feature reads or hand-written product flavors: an F-Droid build that misses a second selector's flag silently links Firebase, which the F-Droid scanner rejects.

### Rust build cache: mbx locally, sccache in CI

Developer machines use mbx through its Cargo shim ([Core setup](../core/skills/setup.md)), which shares compiled artifacts across worktrees and prunes target storage. CI keeps sccache with the GitHub Actions cache backend (`RUSTC_WRAPPER: sccache` in the workflows, `mozilla-actions/sccache-action` in `.github/actions/setup-rust-ci`). Changing local cache setup does not authorize changing CI caching.

### Core source lives in this repository

`core/` is tracked source, not a Git submodule. Land Core and app changes together when shared behavior, generated models or bindings need to stay aligned.

### Number parsing: human input vs machine strings

Amount strings come from two sources that must be parsed differently. Confusing them silently corrupts amounts on locales that group thousands with a dot (de, it, es, nl, pt-BR, da), where `"1.234"` means 1234, not 1.234. Pick the parser by the source of the string.

- **Human input** (text a person typed into a field) is parsed by Core. `GemNumberFormat` (`core/gemstone/src/services/amount/model.rs`) carries the device's decimal separator; its `plain` method and the amount rules (`plain_number`, `value_from_input`) own separators, grouping, leading zeros and Unicode digits. The apps pass the text and the separator and nothing else: iOS `NumberInput.plain/.double` (`ios/Packages/GemstonePrimitives/Sources/NumberInput.swift`), Android `String.plainInputNumber()` / `parseInputNumber()` (`android/gemcore/src/main/kotlin/com/gemwallet/android/math/NumberParser.kt`).
  - A typed value that feeds a Core rule goes to it as text with the number format, so no app holds a parse whose failure it has to swallow. A session that keeps typed text keeps the separator it was created with and reads the text only through those functions, never with `str::parse`.
  - Never read typed text with `Decimal(string:)`, `Double(_:)` or `BigDecimal(_)`: those miss grouping separators and non-Latin digits, so an Arabic or Persian keyboard reads as no amount at all and `"1.234"` in a dot-grouping locale reads 1000x too low. Text with no digit normalizes to an empty string, which every caller treats as no amount.
- **Machine strings** (QR/payment-link amounts, API/exchange payloads, anything the app did not get from a keyboard) never reach the input parser: Core decodes them and hands the apps typed values. If one has to be read app-side, parse it locale-independently; a machine string always uses `.` as the decimal point.
- **Writing into a field.** Text in an editable number field is human input the moment it lands there, so a payment-link amount, the max or a suggestion is written in the device's format. Core hands over a number (an atomic `GemBigInt`, as `GemAmountInput.prefill` carries, or an `f64`), and the app renders it with `GemNumberFormat`'s `input_text` or `value_text` (iOS `NumberInput.format()`, Android `numberFormat()`). A machine string never goes into a field as is: `"0.001"` in a comma-decimal field reads back as 1. Core returns text meant for a field only when it took the separator (`GemAutocloseSession::input_text`).
- **Amounts Core formats for notifications** (`number_formatter::ValueFormatter`, `ValueStyle::Auto`) keep two decimals above one and four significant digits below it, dust included, because a push title has no room for more. The app list formatters keep full precision for dust on purpose.

### iOS localization compiles to String Catalogs, accessors are generated in Core

The localization generator writes one `.xcstrings` String Catalog per table (app, InfoPlist) and the typed `Localized.swift` accessor itself; SwiftGen is not used. Two constraints drove this:

- Xcode's own catalog symbols are internal to the owning target, and `Localization` is a shared SPM package, so the public accessors must come from our tooling.
- The dotted iOS keys (`common.maximum_value`) cannot be derived from the underscore Fluent IDs (`common_maximum_value`); the committed `Localizable.xcstrings` is the source of that mapping, which the generator reads back on every run. Do not delete the catalogs and regenerate from scratch: the mapping, and with it the `Localized.*` API, would be lost.

## Service map

### Screen services

The table locates existing owners and consumers; [TODO.md](TODO.md#screen-coverage-and-existing-infrastructure) tracks remaining migration. Android [cases](#android) are named without their implementation. Check both callers before changing a holder: a one-sided call is only an audit lead.

| Core service | Session | iOS | Android |
| --- | --- | --- | --- |
| `GemAddAssetService` | `GemAddAssetSession` | `AddAssetSceneViewModel` | `AddAssetViewModel` |
| `GemAddressDetailsService` | — | `AddressDetailsSceneViewModel` | `AddressDetailsViewModel` |
| `GemAmountService` | `GemAmountSession`, `GemPerpetualAmountSession`, `GemAutocloseSession` | `AmountSceneViewModel` | `AmountViewModel` |
| `GemAppUpdateService` | — | `AboutUsSceneViewModel`, `RootSceneViewModel` | `AboutUsViewModel`, `InAppUpdateServiceImpl`; `SyncAppUpdate`, `ObserveAppUpdateOffer`, `SkipAppUpdate` |
| `GemAssetDetailsService` | — | `AssetSceneViewModel` | `AssetViewModel` |
| `GemAssetSelectionService` | `GemAssetsFilterSession` | `SelectAssetSceneViewModel`, `WalletSearchSceneViewModel`, `AssetsResultsSceneViewModel` | `BaseSelectAssetViewModel` and its subclasses, `WalletSearchViewModel`, `AssetsResultsViewModel` |
| `GemChainService` | — | `ChainListSettingsSceneViewModel`, `ContactAddressEditorSceneViewModel`, `ImportWalletTypeSceneViewModel`, `SelectableListViewModel` | `ChainListSettingsViewModel`, `ContactChainSelectViewModel`, `ImportWalletTypeViewModel`, `AddAssetViewModel` |
| `GemChainSettingsService` | `GemNodeListSession`, `GemAddNodeSession` | `ChainSettingsSceneViewModel`, `AddNodeSceneViewModel` | `ChainSettingsViewModel`, `AddNodeViewModel` |
| `GemChartService` | `GemChartSession` | `ChartSceneViewModel` | `ChartViewModel` |
| `GemCollectibleService` | — | `CollectibleSceneViewModel`, `ReportNftSceneViewModel` | `CollectibleViewModel` |
| `GemConfirmTransferService` | `GemConfirmation`, `GemCustomFeeSession` | `ConfirmTransferSceneViewModel` | `ConfirmTransferViewModel` |
| `GemContactEditorService` | `GemContactSession`, `GemContactAddressSession` | `ContactEditorSceneViewModel` (+ `nameService`) | `ContactEditorViewModel` (+ `GemNameServiceInterface`) |
| `GemContactService` | — | `ContactsSceneViewModel` | `ContactsViewModel` |
| `GemCurrencyService` | — | `CurrencySceneViewModel` | `CurrencyViewModel`; `SetCurrentCurrency` |
| `GemDeveloperService` | — | `DeveloperSceneViewModel` | `DeveloperViewModel` |
| `GemDeviceService` | — | `AppLifecycleService` | `DeviceObserverService`, `DevicePushSettings` |
| `GemFiatQuoteService` | `GemFiatSession` | `FiatSceneViewModel`, `FiatTransactionsSceneViewModel` | `FiatViewModel`, `FiatTransactionsViewModel` |
| `GemNftService` | — | `CollectionsSceneViewModel` | `CollectionsViewModel`; `GetNftAssetDetails` |
| `GemNotificationService` | — | `InAppNotificationsSceneViewModel` | `InAppNotificationsViewModel` |
| `GemNotificationsService` | — | `NotificationsSceneViewModel`, `RootSceneViewModel` | `DevicePushSettings` behind the push cases |
| `GemPaymentService` | — | `SelectAssetSceneViewModel`, `NavigationRouter` | `SendPaymentViewModel`, `PaymentVerificationViewModel`, `PaymentNavigation` |
| `GemPerpetualDetailsService` | `GemCandleSession` | `PerpetualSceneViewModel`, `PerpetualChartViewModel` | `PerpetualViewModel` |
| `GemPerpetualService` | `GemPerpetualMarketSession` | `PerpetualsSceneViewModel`, `HyperliquidObserverService` | `PerpetualsViewModel`, `HyperliquidObserverService` |
| `GemPortfolioService` | `GemPortfolioSession` | `PortfolioSceneViewModel` | `PortfolioViewModel` |
| `GemPriceAlertService` | `GemPriceAlertSession` | `PriceAlertsSceneViewModel`, `AssetPriceAlertsSceneViewModel`, `SetPriceAlertSceneViewModel` | `PriceAlertsViewModel`, `AssetPriceAlertsViewModel`, `SetPriceAlertViewModel` |
| `GemReceiveService` | `GemReceiveSession` | `ReceiveSceneViewModel` | `ReceiveViewModel` |
| `GemRecentActivityService` | — | `RecentsSceneViewModel`, `RecentAssetsViewModel` | `RecentsViewModel` |
| `GemRecipientService` | `GemRecipientSession` | `RecipientSceneViewModel` (+ `nameService`) | `RecipientViewModel` (+ `GemNameServiceInterface`) |
| `GemRewardsService` | `GemRewardsSession` | `RewardsSceneViewModel`, `RewardsCodeViewModel` | `RewardsViewModel` |
| `GemServiceStatus` | `GemServiceStatusSession` | `ServiceStatusSceneViewModel` | `ServiceStatusViewModel` |
| `GemSettingsService` | — | `SettingsSceneViewModel`, `PreferencesSceneViewModel`, `SecuritySceneViewModel` | `SettingsViewModel`, `PreferencesViewModel`, `SecurityViewModel` |
| `GemSignMessageService` | — | `SignMessageSceneViewModel`, `AuthenticationSceneViewModel` | `SignMessageViewModel`, `AuthRequestViewModel` |
| `GemStakeService` | — | `StakeSceneViewModel`, `DelegationSceneViewModel`, `EarnSceneViewModel`, `ValidatorSelectSceneViewModel` | `StakeViewModel`, `DelegationViewModel`, `EarnViewModel`, `AmountStakeProvider` |
| `GemSupportService` | — | `SupportChatSceneViewModel` | `SupportChatViewModel`; `SendSupportMessage` |
| `GemSwapQuoteService` | `GemSwapSession`, `GemSlippageSession` | `SwapSceneViewModel` | `SwapViewModel` |
| `GemTransactionDetailsService` | — | `TransactionSceneViewModel` | `TransactionViewModel` |
| `GemTransactionsService` | `GemTransactionsFilterSession` | `TransactionsSceneViewModel`, `TransactionSceneViewModel` | `TransactionsViewModel`, `TransactionViewModel` |
| `GemWalletConnectService` | — | `ConnectionsSceneViewModel`, `WalletConnectorService` | `ConnectionsViewModel`, `ConnectionViewModel`, `ConnectionProposalViewModel`, `AuthRequestViewModel`, `WalletConnectCoordinator` |
| `GemWalletHomeService` | — | `WalletSceneViewModel`, `NetworkAssetsSceneViewModel` | `WalletViewModel`, `NetworkAssetsViewModel`; `GetWalletHomeState` |
| `GemWalletService` | `GemVerifyPhraseSession`, `GemTermsSession` (accept terms) | `WalletsSceneViewModel`, `WalletDetailSceneViewModel`, `WalletImageSceneViewModel`, `PrivateKeyExportViewModel` and the onboarding view models | `WalletsViewModel`, `WalletDetailViewModel`, `WalletImageViewModel`, `SecretDataViewModel`, `PrivateKeyAccountsViewModel`, `CreateWalletViewModel`, `ImportWalletViewModel`, `MainViewModel` |
| `GemWalletSessionService` | — | `RootSceneViewModel`, `NavigationRouter` | `AppViewModel`, `NotificationNavigation`; `GetSession`, `GetCurrentWalletId` |

`GemConfirmation` is one confirmation in flight: it owns the screen's choices, its phase and the send it signs under one lock, because what it signs holds Rust-only data. An app calls a command and reads `snapshot()` again, and `prepare_submit(revision)` refuses a tap on a plan the screen no longer shows.

`GemNameService` is the [shared-component dependency](#a-service-never-hands-out-another-service) that `AddressInputViewModel` and `NameRecordViewModel` take; a parent passes it down beside its own service.

### Composition and lifecycle services

These serve Core composition or native lifecycle integration; reach their domain answers through the owning screen service. Names in the second column drop `Gem` and `Service`:

| Core service | Composed by |
| --- | --- |
| `GemBalanceService`, the only writer of balance rows | AddAsset, AppStart, AssetDetails, AssetDiscovery, AssetSelection, Confirm, FiatQuote, Navigation, Payment, Perpetual, Receive, Rewards, Search, Stream, SwapQuote, TransactionState, Transactions, WalletHome |
| `GemAssetsService` | AddAsset, AppStart, AssetDetails, Balance, Chart, Confirm, Fiat, Navigation, Payment, Perpetual, PerpetualDetails, PriceAlert, Receive, Search, Stake, SwapQuote, Transactions, WalletConnect |
| `GemExplorerService` | AddAsset, AddressDetails, AssetDetails, ChainSettings, Chart, Collectible, ConfirmTransfer, SignMessage, Stake, TransactionDetails, Wallet |
| `GemPriceService` | Assets, Chart, Confirm, Currency, Perpetual, Portfolio, Search, Stream |
| `GemStreamSubscriptionService` | AssetDetails, Balance, Stream, SwapQuote |
| `GemSwapService` | AssetDetails, AssetSelection, ConfirmTransfer, SwapQuote |
| `GemConfigService` | AppStart, AppUpdate, FiatQuote, Perpetual, Rewards, Stake, SwapQuote |
| `GemBannerService` | AppStart, AssetDetails, WalletConfiguration, WalletHome |
| `GemSimulationService`, `GemScanService` | Confirm, WalletConnect |
| `GemConfirmService` | ConfirmTransfer |
| `GemSearchService` | AssetSelection |
| `GemFiatService` | FiatQuote, Stream |
| `GemAssetDiscoveryService` | AppStart, WalletHome |
| `GemAvatarService` | Collectible, Wallet |
| `GemAuthService` | FiatQuote, Rewards |
| `GemWalletConfigurationService` | AppStart, Stream |
| `GemSubscriptionService` | Device |
| `GemDeviceKeyService` | Auth, and the device signer on both apps |

Services a native host holds:

| Core service | iOS | Android |
| --- | --- | --- |
| `GemAppStartService` | `OnstartService`, `AppLifecycleService` | `MainViewModel`, `AppLifecycleCoordinator` |
| `GemConnectionService` | `ConnectionStatusObserver` | `ConnectionStatusObserver`; `ObserveRefreshInterval` |
| `GemStreamService` | `StreamObserverService` | `StreamObserverService` |
| `GemPerpetualStreamService` | `HyperliquidObserverService` | `HyperliquidObserverService`; `PerpetualObserver` |
| `GemTransactionStateService` | `TransactionStatusService` | `TransactionStatusService` |
| `GemWalletConnectClient` | `WalletConnectorService` | `WalletConnectCoordinator` behind the WalletConnect cases |
| `GemSecurityService` | `BiometryAuthenticationService`, `LockSceneViewModel` | `LockTimer` |
| `GemPreferencesService` | `ObservablePreferences` | `UserConfig` |
| `GemWalletPreferencesService` | `ObservableWalletPreferences` | `WalletPreferencesConfig` |
| `GemNavigationService`, `GemDeeplinkService` | `NavigationRouter` | `WalletNavigator`; `NotificationNavigation`, `PendingNavigationCoordinator` for navigation |
| `GemNodeService` | `NodeRequestProvider` | — |

These searches locate possible concrete consumers or multiple owners. Exclude composition roots, previews, pure rule objects and dependencies passed only to children; a hit alone does not justify a wrapper.

```
rg -o "(let|var) \w+: (any )?Gem\w+Service(Protocol)?" ios/Features --glob '*ViewModel.swift'   # >1 per file, or no Protocol
rg -o "val \w+: Gem\w+Service\b" android/features --glob '*ViewModel*.kt'                       # concrete class
```

### App services

Native hosts and adapters retain platform work while delegating shared behavior to Core:

| Service | Notes |
| --- | --- |
| [`AppService/RateService`](../ios/Packages/FeatureServices/AppService/RateService.swift) | App Store review prompt |
| [`AppService/AppLifecycleService`](../ios/Packages/FeatureServices/AppService/AppLifecycleService.swift) | Scene phase orchestration of observers |
| [`AppService/OnstartService`](../ios/Packages/FeatureServices/AppService/OnstartService.swift) | OS security checks, URL cache and launch orchestration |
| [`ConnectionStatusService`](../ios/Packages/FeatureServices/ConnectionStatusService) | Connectivity |
| [`StreamService`](../ios/Packages/FeatureServices/StreamService) | Native socket observation and cancellation; `GemStreamService` owns session preparation, subscriptions, and currency selection on both apps |
| [`WalletConnectorService`](../ios/Packages/FeatureServices/WalletConnectorService) | WalletConnect relay socket and the events of `GemWalletConnectClient` |
| [`SystemServices`](../ios/Packages/SystemServices) | Connectivity, image gallery, local store |

### Intentional platform differences and compatibility

These choices explain apparent parity gaps. They do not authorize copying shared decisions into the apps. Remaining migrations live in [TODO.md](TODO.md).

| Area | Contract |
|---|---|
| Authentication | Android gates secret reads at each call site and, when authentication is enabled, wraps the wallet-password keyset with a Keystore key that needs a recent device credential or strong biometric; iOS gates the secret read itself. A new Android caller must request authentication. The iOS app lock unlocks only after reading its access-controlled lock key through the context that passed authentication; Android unlocks on the prompt result. Wallet auth uses the Ethereum signature scheme (`AUTH_CHAIN`) on every chain; rejecting other schemes is intentional. |
| App cover | While the lock is on, iOS covers the app at once in the background and after a short grace when inactive; Android draws a plain cover in its own window when focus leaves every Gem window or Gem stops (`PrivacyCover`) and keeps the saved recent apps preview hidden. Gem's own prompts leave the screen uncovered: on iOS the Face ID, passcode and notification permission prompts start only in `BiometryAuthenticationService`, protected `LocalKeystorePassword` reads and `GemstoneNotificationPermissions`, which mark them on the shared `SystemPrompt`, and an inactive spell that one of them is part of stays uncovered until Gem is active again or goes to the background. Android marks the biometric prompt and the notification permission request the same way. |
| Lock period | The cover never starts it: it starts when Gem goes to the background (iOS) or stops (Android), and is checked once when Gem is active or starts again. Android checks it before Gem draws, so the cover comes off at once while the lock period has not passed. |
| Refresh | Wallet home receives socket prices and refreshes on pull; it intentionally has no interval timer. Socket reconnect delay is capped at 30 seconds. `debugLog` and stream diagnostic logging compile out in release. |
| One-sided features | iOS support-image previews use `image_file`. Invalid-mnemonic highlighting is on Android and on iOS 26 and later. Developer tools may differ (`deeplink_url` on iOS, `platform_store` on Android). Add the counterpart only when the feature is required. |
| Equivalent integration | Perpetual banners use native navigation on each app; both observable preference adapters call `GemPreferencesService.set_perpetual_enabled`. |
| Platform authentication outcomes | Both apps read `GemAuthPromptOutcome.error_text`; only Android needs `retry_delay_milliseconds`. |
| Notifications | Android's adapter retains application context for permission status and system settings (`FLAG_ACTIVITY_NEW_TASK`); the permission request itself runs through the activity collector. |
| Hidden features | Earn exists on both apps behind `EARN_OFFERED` in [`config/stake.rs`](../core/gemstone/src/config/stake.rs). Its flag-disabled screens and services remain live code. |
| Compatibility cleanup | Keep the legacy store fallback in Android's `TinkGemPreferences` and the iOS `FileMigrator` moves until install-base evidence allows removal. The bare `zh` locale supports installed clients. A date alone is not proof that removal is safe. |
| Build and styling exceptions | iOS rounds the swap-again button only on iOS 26 and later. Android disables selected lint tasks for UniFFI-generated Kotlin. |
| Stream diagnostics | Status sections, concurrent endpoint checks and latency outcomes come from `GemServiceStatus`. The existing `GemStreamConnection` port supplies iOS ping/pong timing and Android’s latest WebSocket upgrade timing (updated on reconnect). |
| Provider limitation | The TON verified-collection allowlist stays hardcoded until an authoritative source is available. |

Different export usage is not evidence of duplicated policy. Check the actual path before adding calls for symmetry. A test, a mock or a preview is not a caller: an export only they read is trimmed, and the fixture is built literally or from the list form. The exception is a test double that has to answer as Core does, such as the confirmation doubles that ask `confirm_error_info` for their error sheet; `just check-ffi` names those.
