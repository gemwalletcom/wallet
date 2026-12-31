# Feature architecture

Use the relevant sections when changing shared feature behavior or its app integration. These are current ownership contracts, not a mandate to migrate adjacent code. Resolve disagreements with source using [guidance precedence](../AGENTS.md#using-the-guidance).

## Find the Relevant Contract and Example

Read the contract and the named implementation, then the actual owner and callers being changed. Examples illustrate the named responsibility; snippets with `...` are abbreviated, not complete implementations. Check the current signature before copying one. An open TODO identifies existing debt, not a second endorsed pattern. Preserve the worked examples when updating guidance, correcting stale details in place.

| Task | Contract | Source to inspect |
|---|---|---|
| Pure feature rule | [§ 1](#1-rules-are-pure-and-have-a-test-that-flips), [§ 6](#6-where-derived-domain-answers-live) | [`price_alert/rules.rs`](../core/gemstone/src/services/price_alert/rules.rs), including its tests |
| Service orchestration and store port | [§ 2](#2-the-service-orchestrates-it-owns-its-store-and-depends-on-services), [§ 4](#4-the-store-trait-is-the-apps-only-persistence-obligation) | [`price_alert/mod.rs`](../core/gemstone/src/services/price_alert/mod.rs), [`store.rs`](../core/gemstone/src/services/price_alert/store.rs) |
| Screen state, list rows, or what a view may name | [§ 3](#3-return-one-record-that-answers-the-whole-question), [§ 5](#5-the-app-maps-it-does-not-decide) | [`fiat/session.rs`](../core/gemstone/src/services/fiat/session.rs), [`assets/model.rs`](../core/gemstone/src/services/assets/model.rs) |
| Sheets, dialogs, and in-flight actions | [App-side state](#the-apps-hold-one-value-per-fact-too) | [`PreferencesSceneViewModel.swift`](../ios/Features/Settings/Sources/Settings/ViewModels/PreferencesSceneViewModel.swift), [`SignMessageViewModel.kt`](../android/features/wallet_connector/viewmodels/src/main/kotlin/com/gemwallet/android/features/wallet_connector/viewmodels/SignMessageViewModel.kt) |
| App mapping, dependency ownership, or construction | [§ 5](#5-the-app-maps-it-does-not-decide), [§ 7](#7-at-most-one-core-service-observed-reads-are-queries), [§ 8](#8-services-are-injected-never-constructed-at-a-call-site) | The changed screen's view model and its factory/Hilt provider; follow the examples in those sections |
| List rows and sections | [§ 5](#a-list-row-renders-from-one-shared-row-model) | [`ListItemModel.swift`](../ios/Packages/Components/Sources/Types/ListItemModel.swift), [`ListItemModel.kt`](../android/ui/src/main/kotlin/com/gemwallet/android/ui/components/list_item/ListItemModel.kt), [`ListSections.kt`](../android/ui/src/main/kotlin/com/gemwallet/android/ui/components/list_item/ListSections.kt) |
| Loading UI | Shared [reuse rule](../skills/engineering-principles.md#clean-code-principles) | Current screen state first; [`LoadingView.swift`](../ios/Packages/Components/Sources/LoadingView.swift), [`LoadingScene.kt`](../android/ui/src/main/kotlin/com/gemwallet/android/ui/components/screen/LoadingScene.kt) |
| REST or JSON-RPC client | [§ 12](#12-a-clients-requests-are-one-enum-the-client-only-sends) | [`AptosClient`](../core/crates/gem_aptos/src/rpc/client.rs) for direct sends, [`TronGridClient`](../core/crates/gem_tron/src/rpc/trongrid/client.rs) for shared credentials, [`SolanaRpc`](../core/crates/gem_solana/src/jsonrpc.rs) for RPC |
| Tests and fixtures | [§ 10](#10-tests) and the platform testing guide | The owner's existing tests, [`primitives/src/testkit/asset_mock.rs`](../core/crates/primitives/src/testkit/asset_mock.rs) for fixtures, [`gem_client/testkit.rs`](../core/crates/gem_client/src/testkit.rs) for wire behavior |
| Async result freshness | [Session contract](#a-screen-whose-state-changes-is-a-session), [Performance](PERFORMANCE.md) | [Fiat session](../core/gemstone/src/services/fiat/session.rs), [retained confirmation](../core/gemstone/src/services/confirm/confirmation.rs) |
| Atomic writes and retries | [Store contract](#atomic-changes-concurrent-publication-and-query-contracts), [command outcomes](#a-command-names-its-commit-and-recovery-behavior) | [Native balance update](../ios/Packages/Store/Sources/Stores/BalanceStore.swift), [Android transaction runner](../android/data/services/gemstone/src/main/kotlin/com/gemwallet/android/data/services/gemstone/stores/PerpetualStore.kt); `BalanceStoreTests` and `BalancesDaoTest` are the paired adapter tests (MIG6) |
| Name a screen, view model, query or port | [Names](#names) | The same kind in the sibling app |
| Choose and complete a migration item | [Working one item](TODO.md#working-one-item), [screen coverage](TODO.md#screen-coverage-and-existing-infrastructure) | [Service map](#screen-services), [closing checks](../skills/quality-checks.md#closing-matrix) |

For a service change, follow the price-alert example through [Core](#service-example-price-alerts), [store adapters](#store-adapter-example-price-alerts), [construction](#construction-example-price-alerts) and [screen calls](#direct-service-calls-and-observed-reads). Use the [service map](#service-map) to find existing owners and callers. Read [§ 13](#13-shapes-that-were-tried-and-reverted) only for rejected-design rationale; subsystem contracts remain in their own documents.

## The one rule

**Core decides. The apps ask, render, and store.**

Shared business decisions belong in Core: filters, thresholds, gates, ordering and the meaning of displayed state. Platform rendering and [intentional feature differences](#intentional-platform-differences-and-compatibility) remain native.

Everything else is platform work: rendering, navigation, observation, secure storage, keychain and biometrics, and the SQL that stores rows.

Gemstone is the mobile entry point to shared business behavior and reuses the existing Core crates. A command calls the owning service; an observed database value feeds a Core projection; a user event updates a pure session and its derived state. Full migration does not require a new session for every screen, an FFI call for every label, or replacing Room and GRDB. Use the smallest existing owner and delete the app path it replaces.

Fix ownership violations in the path being changed under the shared [engineering principles](../skills/engineering-principles.md#fix-causes-not-symptoms). Record larger unrelated migrations in [TODO.md](TODO.md); these contracts do not authorize broad adjacent refactors.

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

```swift
public struct SwapScene: View {
    @State private var model: SwapSceneViewModel
    ...
}
```

```kotlin
@Composable
fun SwapScreen(..., viewModel: SwapViewModel = hiltViewModel()) {
    val pay by viewModel.payAsset.collectAsStateWithLifecycle()
    ...
    SwapScene(pay = pay, ...)
}
```

## 1. Rules are pure and have a test that flips

A rule is a function or receiver method that takes values and returns an answer. It performs no I/O, holds no service dependency and does not read the clock. Pass time in as a value when it is part of the decision. Pure does not mean publicly exported: use the narrowest Rust visibility and shape the FFI-facing API according to § 6.

```rust
// services/confirm/rules.rs
pub fn selectable_fee_assets(assets: Vec<Asset>, balances: Vec<GemAssetBalance>, prices: Vec<AssetPrice>) -> Vec<GemFeeAsset> {
    balances
        .into_iter()
        .filter(|balance| balance.available > num_bigint::BigUint::from(0u32))
        .filter_map(|balance| {
            let asset = assets.iter().find(|asset| asset.id == balance.asset_id)?.clone();
            let price = prices.iter().find(|price| price.asset_id == balance.asset_id).cloned();
            Some(GemFeeAsset { asset, balance, price })
        })
        .collect()
}
```

Its test follows Core's `test_<function_name>` convention, covers the meaningful cases together, and fails if the rule flips:

```rust
#[test]
fn test_selectable_fee_assets() {
    let funded = Asset::from_chain(Chain::Tempo);
    let empty = Asset::from_chain(Chain::Ethereum);

    let balances = vec![
        GemAssetBalance { asset_id: funded.id.clone(), ..GemAssetBalance::mock_with_available(1) },
        GemAssetBalance { asset_id: empty.id.clone(), ..GemAssetBalance::mock_with_available(0) },
    ];

    let selectable = selectable_fee_assets(vec![funded.clone(), empty.clone()], balances, vec![]);

    assert_eq!(selectable.iter().map(|fee| fee.asset.id.clone()).collect::<Vec<_>>(), vec![funded.id]);
}
```

The module is `pub(crate) mod rules`, so a `pub fn` inside it is still crate-private. Verify changed domain rules using the shared [test-intent rule](../skills/engineering-principles.md#tests).

## 2. The service orchestrates; it owns its store and depends on services

A service composes rules with I/O. It may hold its own feature store and narrow platform ports. For another domain, it depends on that domain's service, never its store — a store belongs to one owner, and reaching around that owner creates a second read path it cannot see.

Inspect the dependency graph before replacing a foreign-domain store with its service. Never introduce an `Arc` cycle to satisfy this rule; split out a narrow query service, invert the dependency, or redesign the ownership boundary first. `GemWalletService` already depends on `GemWalletSessionService`, so making the session service depend back on the wallet service would be worse than the store debt it replaces.

`GemWalletSessionService` is the narrow query service for wallets: it answers `get_wallets`, `get_wallet` and `require_wallet` and depends on nothing but its two stores, so balance, subscription, device and asset discovery read wallets through it rather than holding `GemWalletStore`. Three holdings are kept, each because the owner already depends on the holder: `GemWalletSessionService` and `GemAvatarService` hold `GemWalletStore` (`GemWalletService` holds both), and `GemStreamSubscriptionService` holds `GemBalanceStore` (`GemBalanceService` holds the subscription service). A kept holding is a named exception, not a precedent — record why it is kept where it is declared.

A store that is a platform port rather than a domain — `GemFileStore`, `GemWalletSessionStore`, `GemDevicePlatform`, `GemNotificationPermissions` — is not a foreign-domain store and several services may hold it.

```rust
// services/confirm/mod.rs
#[derive(uniffi::Object)]
pub struct GemConfirmService {
    gateway: Arc<GemGateway>,
    balance: Arc<GemBalanceService>,
    price: Arc<GemPriceService>,
    assets: Arc<GemAssetsService>,
    ...
}

impl GemConfirmService {
    pub async fn fee_assets(&self, wallet_id: WalletId, chain: Chain) -> Result<Vec<GemFeeAsset>, GemConfirmError> {
        let fee_asset_ids = chain_fee_asset_ids(chain);
        if fee_asset_ids.is_empty() {
            return Ok(Vec::new());
        }
        let (assets, balances, prices) = futures::join!(
            self.assets.assets(fee_asset_ids.clone()),
            self.balance.balances(wallet_id, fee_asset_ids.clone()),
            self.price.prices(fee_asset_ids),
        );
        Ok(rules::selectable_fee_assets(assets?, balances?, prices?))
    }
}
```

`GemConfirmError` implements `From<GemServiceError>` once in `error.rs` (see [§ 9](#9-errors)), so the three reads use `?` and keep `Cancelled` and `Offline` instead of folding every failure into `Load`.

The method is thin: gather inputs, call the rule, return. It stays on the plain `impl` because the confirm screen reads fees through `GemConfirmTransferService`. Product or domain-decision branching belongs in `rules.rs`; I/O sequencing, error propagation and empty-work short circuits may remain in the service.

### Secure, fast, simple, powerful

Judge a change against those four. **Secure:** a secret, a signature, and a confirmation stay explicit and fail closed. **Fast:** the user waits only for work that must happen in order. **Simple:** one owner, on the path that already exists. **Powerful:** the shared rule covers the next chain, not a one-off beside it.

Independent reads are the usual way to stay fast. Two reads that do not use each other's result run together. Awaiting the first before starting the second only adds a round trip. Use `futures::try_join!` when each call returns `Result`, and `futures::join!` when a caller still matches a non-error outcome. The XRP preload is the small case: the sender account and whether the destination exists are separate calls, so [`get_transaction_preload`](../core/crates/gem_xrp/src/provider/preload.rs) starts both:

```rust
let (sender, destination_exists) = futures::try_join!(
    self.get_account_info_full(&input.sender_address),
    self.account_exists(destination),
)?;
```

A later step that needs an earlier result stays sequential. That ordering is the [staged load](#a-staged-load-names-what-each-stage-waits-for). Do not overlap a write, a signature, or a step that must fail closed before the next one starts.

**Sync reads require an already-held value.** `GemWalletSessionStore.get_current_wallet_id` and preferences are synchronous. `GemWalletStore.get_wallet` and `get_wallets` stay async because Room must read off main, even though GRDB can read synchronously. Await database reads through their owner; reuse observed values for rendering. Never add a blocking DAO query or `runBlocking` to make the platforms look alike.

### Service example: price alerts

[`GemPriceAlertService`](../core/gemstone/src/services/price_alert/mod.rs) shows a service combining an API client, preferences, its own store, the device service and a platform permission port:

```rust
#[derive(uniffi::Object)]
pub struct GemPriceAlertService {
    api: Arc<GemDeviceApiClient>,
    preferences: Arc<GemPreferencesService>,
    store: Arc<dyn GemPriceAlertStore>,
    device: Arc<GemDeviceService>,
    permissions: Arc<dyn GemNotificationPermissions>,
}
```

Its refresh reads both sources, asks the rule for a diff, then commits that diff:

```rust
pub async fn sync(&self, asset_id: Option<AssetId>) -> Result<(), GemServiceError> {
    let remote = self.api.client.get_price_alerts(...).await.map_err(GemApiError::from)?;
    let local = self.store.get_price_alerts(asset_id).await?;
    let changes = rules::reconcile(local, remote);
    if changes.delete_ids.is_empty() && changes.alerts.is_empty() {
        return Ok(());
    }
    self.store.update_price_alerts(changes.alerts, changes.delete_ids).await
}
```

Continue with the [store adapters](#store-adapter-example-price-alerts), [construction](#construction-example-price-alerts) and [screen calls](#direct-service-calls-and-observed-reads) below.

Node selection illustrates this boundary: `GemChainSettingsService.check_node` owns URL validation, the network-id check and node status. `GemGateway`, `GemSwapper` and `GemSimulationService` take `GemNodeService` for the selected node. Gateway preferences hold gateway state such as HyperCore agent data, never a second node selection. The stored selection is always a node the chain offers: `GemNodeService::select_node` resolves it against the built-in and added nodes, and `GemAppStartService::run` re-resolves every stored selection before its network steps, replacing only a selection the user has not changed meanwhile, so a node an update removed is not used past the next launch.

### No trivial exports

An export earns its place by making a decision. A function that looks up a constant for a variant, or wraps a value the app already holds so the app can ask for it back, is not a decision — it is a second spelling of a `match` the app will write anyway, plus an FFI crossing per call. An icon name per row key and a title per enum case are the two usual forms; both belong on the enum as data the screen record already carries, resolved once in the app's [mapper](#one-mapper-per-app-names-every-core-key-it-renders).

The test is what the caller could not have worked out: if the answer depends only on the variant, the variant is the answer and the app maps it. If it depends on state, configuration, a chain rule or several values at once, it is a decision and Core owns it.

The one exception is a [projection](#a-row-is-projected-from-its-value-never-fetched-from-a-service).

**A fixed value is a generated constant, not an export.** A debounce, a timeout, a limit or a fixed list of options takes no input, so asking Core for it is a crossing per read. It lives in [`constants.rs`](../core/gemstone/src/constants.rs), which Core's own code reads, and `just generate-models` writes it to both apps as `GemConstants`. A constant is a plain value: a number, a string, a duration (Swift `Duration`, Kotlin `kotlin.time.Duration`) or a list of enum cases (a generated model enum as the app's own type). A record is not a constant; its fields are, and whoever needs the record builds it. A generator test fails when a checked-in constants file is stale. A value that depends on an input (a chain, a locale, a wallet) or is built by a formatter stays a function.

**An export also loses its place when the last app caller goes**, because the generated interface, the wrapper and the mock requirement stay behind on both apps. `just check-ffi` reports every exported function and method of an exported `impl` that no app calls outside its tests, mocks and previews; a function Core still uses keeps its body and loses only the export, one nothing uses is deleted. The composition services are where this happens most, and `GemExplorerService` is the finished shape: only its constructor is exported, because the composition root builds the object, while `get_address_url` and `get_transaction_link` sit in a plain `impl` block that the screen services call — every screen reads its explorer link through [its own screen service](#composition-services-are-reached-through-the-screen-service).

### A staged load names what each stage waits for

A load that fans out and then narrows is a graph, not a list, and the graph has to be written down before anyone reorders it. [`GemConfirmService.load`](../core/gemstone/src/services/confirm/mod.rs) is the worked example:

```
        ┌─ preload ────────┐ metadata
        ├─ fee rates ──────┤
start ──┼─ scan ───────────┼──▶ validate scan ──▶ select fee rate ──▶ transaction load ──▶ confirm data
        ├─ simulate ───────┤                                          (metadata + gas price)
        └─ pending nonces ─┘
```

The five openers run together and every one of them is awaited before the first gate. The pending nonces are a local read of the sender's own pending sends, made only on the EVM chains `EVMChain::is_pending_nonce_supported` names; the preload's nonce becomes the first one at or above it that no pending send holds. What comes after is ordered for two different reasons, and they are not interchangeable:

- **Data.** The transaction load needs the preload's metadata and the gas price of the selected fee rate. It needs nothing from the scan or the simulation.
- **Policy.** The scan verdict and the simulation gate the load anyway, because a rejected input must cost no provider work. A transport failure in the preload or the fee rates is reported before the scan verdict is read, so a malicious verdict is only ever surfaced for an input that would otherwise have loaded.

**The scanner fails open.** A scanner outage yields no verdict and the send continues; only an explicit `is_malicious` or an unmet `is_memo_required` stops it. That is the policy, not an oversight; changing it is a product decision rather than a performance one.

**A WalletConnect simulation fails open too**, and was weighed as its own decision (D73, 2026-09-22). `GemSimulationService::simulate_send_transaction` returns an empty `SimulationResult` when no provider can answer, so a review of a request whose simulation failed looks the same as a review of a request that changes nothing. The alternative considered was carrying a "simulation unavailable" warning through the existing warning rows; it was not taken, so an outage never blocks signing and never adds a row. The validation warnings computed before the simulation are unaffected either way.

Before moving any stage earlier, audit what the stage actually does on every provider — "load" is not a promise of read-only. Every chain family but one answers `get_transaction_load` with RPC estimates and local arithmetic. HyperCore is the exception: its swap and perpetual path creates and persists an agent keypair in the secure store and writes approval-cache preferences, so starting it before the scan verdict would provision durable credentials for transactions the scanner then rejects. That single provider is why the gate stays where it is, and an implementation commit has to move the provisioning out of the load first — the overlap is safe for the read-only families only once each one is pinned as read-only.

The order itself is tested, not assumed: a malicious verdict must leave the chain unasked, and a clean verdict must let the load through.

## 3. Return one record that answers the whole question

A screen that needs five things should make one call, not five. Core assembles the answer.

```rust
#[derive(Debug, Clone, uniffi::Record)]
pub struct GemConfirmSnapshot {
    pub revision: u64,
    pub is_sending: bool,
    pub transfer: GemTransferData,
    pub action: Option<GemConfirmAction>,
    pub header: GemConfirmHeader,
    pub view_state: GemConfirmViewState,
    pub network_fee: Option<GemNetworkFeeScreen>,
}
```

Three things this record gets right:

**The record carries what the screen shows, not what Core signs with.** The signing input (gas, chain metadata such as UTXO lists, the raw simulation) stays in the Core object that owns the screen; the app gets display values, and asks that object for anything derived from the signing input, such as fee rate rows, instead of sending a record back.

**A recoverable failure is a value, not an error.** An unaffordable transfer still has a fee, fee rates and a simulation to render, so Core keeps the amount as a result next to the fee and the signing data it belongs to, rather than collapsing the whole load:

```rust
pub struct ConfirmTransaction {
    pub data: GemConfirmData,
    pub fee: GemConfirmFee,
    pub amount: Result<TransferAmount, GemConfirmError>,
    pub swap_quote: Option<ConfirmSwapQuote>,
}
```

A fee that exists always comes with what it would sign, so no screen can show one without the other. The error is the same `GemConfirmError` every other confirm failure uses, carrying the `Asset` it names and a `GemBalanceRequirement` (required, available, shortfall), so the app renders it the same way whether it came from the load or the send.

**State that travels together is one type.** An approval is either an exact amount or unlimited — never a string plus a boolean the caller has to reassemble:

```rust
#[derive(Debug, Clone, uniffi::Enum)]
pub enum GemApprovalValue {
    Exact { value: GemBigUint },
    Unlimited,
}
```

### A list row is a record of choices

A row is the smallest case of this rule and the one the codebase repeats most. Core returns what the row *means* — which name it shows, whether the symbol would repeat that name, what sits underneath, what trails it — and the app turns each case into a widget. A list whose entries are fixed and unconditional is not one of these: the tab bar names three or four destinations with no rule behind them, so it stays app-side until a destination becomes conditional. The record carries the value the row shows, already formatted, and the name of every outcome the row draws. It carries the choices that would otherwise be re-made, differently, in each list on each platform.

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct GemAssetRowStyle {
    pub title: GemAssetTitleStyle,
    pub shows_symbol: bool,
    pub subtitle: GemAssetSubtitleStyle,
    pub trailing: GemAssetTrailingStyle,
}
```

The screen asks its service for the style once and passes it down, so wallet, search, select and network-asset lists all render from one answer and a change to what a row means is one edit in Core. The style names the choices; a second projection resolves them against the asset, so neither app reads a title rule:

```rust
pub fn asset_row_text(asset: &Asset, style: GemAssetRowStyle) -> GemAssetRowText {
    let chain_asset = ChainAsset::from_chain(asset.chain());
    let title = match style.title {
        GemAssetTitleStyle::Asset => asset.name.clone(),
        GemAssetTitleStyle::CanonicalAsset => match asset.id.is_native() {
            true => chain_asset.asset.name.clone(),
            false => asset.name.clone(),
        },
        GemAssetTitleStyle::Network => chain_asset.network_name.clone(),
    };
    GemAssetRowText {
        symbol: (style.shows_symbol && title != asset.symbol).then(|| asset.symbol.clone()),
        network: (style.subtitle == GemAssetSubtitleStyle::Network && !asset.id.is_native()).then(|| chain_asset.network_name.clone()),
        title,
    }
}
```

The row model holds the record and reads it; `name` is `text.title` on both apps, `symbol` is `text.symbol`, and a network subtitle is `text.network` or nothing. Before this, a network title read "TON" on iOS and "Gram" on Android, and the symbol was hidden against the row's title on one app and the raw asset name on the other.

`GemValidatorRow`, `GemFiatQuoteRow`, `GemWalletRow` and `GemBalanceRow` are the same shape for their lists. A session is for a screen the user drives, with events and a derived view state; a projection of one value that answers the same way every time is a row. The thing to look for in a row model is a decision the record could carry: if both apps compute it, it belongs in the record, not in two view models.

### The record carries the finished value, not the ingredients

An app that receives a number and a flag has to decide what to print, and two apps decide differently: which locale groups a block height, whether a missing chain id is a dash or an empty cell, what a boolean sync flag looks like. None of that is a platform capability; it is the same answer computed twice.

So the row carries the value and names the outcome:

```rust
pub enum GemNodeCheckRow {
    ChainId { value: String },
    InSync { state: GemNodeSyncState },
    LatestBlock { value: GemFormattedNumber },
    Latency { milliseconds: u32 },
}
```

`ChainId` arrives printable, with the placeholder already substituted, and `LatestBlock` arrives as a [`GemFormattedNumber`](#a-number-crosses-as-a-value-and-a-style-never-as-a-string-or-a-callback) that each app renders through its one `text()`, so neither app carries a formatter or a placeholder for them. `InSync` carries a named state rather than a `bool`, because a boolean forces the app to decide what the state means. `Latency` stays a number because its text is a localized template with a number in it, and that template lives in the app's catalog.

The app is then a map over the rows, and the only thing it decides is which widget draws each one:

```swift
case let .ready(check): .data(check.rows().map { ListItemField(title: $0.title, value: $0.text) })
```

```kotlin
is GemAddNodePhase.Ready -> "" to phase.check.rows().map { it.uiModel(context) }
```

iOS draws the sync state as an emoji in the value column and Android as a tinted icon in the accessory slot. Which widget draws a case is layout; neither app decides what the state means.

Two things still map per platform, and only two: the localized label for each case, and the glyph or colour for each named outcome. Anything else in a row model — a formatter, a placeholder, a ternary over a flag — is a decision that belongs in the record.

The same holds for a value sent on the wire. Rejecting a WalletConnect proposal is one Core answer: `reject_session` takes the named reason and Core sends the protocol crate's `Reason` for it — the CAIP-25 code and the message the dApp receives, written once beside every other WalletConnect error code — and each app maps only its own error type onto the named reason, which is the one thing Core cannot see.

```swift
try await client.rejectSession(proposalId: proposal.id, reason: GemWalletConnectRejectionReason(from: error))
```

```kotlin
client.rejectSession(proposalId = proposal.id, reason = reason)
```

### A plain list is Core sections of one shared row, rendered by one builder per app

A row that shows a title with a value, an amount, a duration, a toned label, a date, a network, a link, an icon, an address to copy, a loading placeholder or an error is the same row on every screen. It crosses once, as [`models/list.rs`](../core/gemstone/src/models/list.rs):

```rust
pub enum GemListRow {
    Notice { title: GemListRowTitle, message: Option<GemLocalizedText>, kind: GemNoticeKind },
    Text { title: GemListRowTitle, value: String },
    Amount { title: GemListRowTitle, amount: GemFormattedNumber, info: Option<GemInfoTopic> },
    Duration { title: GemListRowTitle, parts: Vec<GemDurationPart>, info: Option<GemInfoTopic> },
    Label { title: GemListRowTitle, text: GemLocalizedText, tone: GemValueTone, info: Option<GemInfoTopic>, progress: bool },
    Verification { title: GemListRowTitle, status: VerificationStatus, info: Option<GemInfoTopic> },
    Date { title: GemListRowTitle, date: DateTime<Utc> },
    Network { title: GemListRowTitle, chain: Chain, name: String },
    Link { title: GemListRowTitle, value: Option<String>, icon: GemListRowIcon },
    Url { title: GemListRowTitle, value: Option<String>, icon: GemListRowIcon, url: String, target: GemUrlTarget },
    Toggle { title: GemListRowTitle, value: Option<String>, icon: GemListRowIcon, is_on: bool },
    Picker { title: GemListRowTitle, value: String, icon: GemListRowIcon },
    Icon { chain: Chain },
    Address { address: String, copy: GemCopy },
    Explorer { name: String, url: String },
    Loading,
    Error { error: GemServiceError },
    ...
}

GemGroup::untitled(vec![GemListRow::explorer(&details.link)])
GemGroup::section(GemListSectionTitle::Balances, balances)
```

Four things make this work, and all four are load-bearing:

1. **A screen's record returns `Vec<GemGroup>`** of row items and declares no section or row type of its own. `GemAddressDetails::sections()` is the reference: `GemGroup::section(title, rows)` builds a titled group and `GemGroup::untitled(rows)` one with no header. A plain list is the same [`GemGroup`](#a-screen-of-groups-is-one-gemgrouplist) the pickers use, holding `GemListItem::Row` items, so there is one section type.
2. **The row carries the finished value.** `Text` carries printed text, `Amount` carries a `GemFormattedNumber` each app renders through its existing formatter, and `Address` carries the [copy model](#one-copy-model-for-every-address-phrase-and-key) with the shortened display already computed. A row that owns its title answers it in Core (`GemBalanceRow::title()`).
3. **Titles are two shared enums**, `GemListRowTitle` and `GemListSectionTitle`, resolved in the one shared localization file per app — iOS `PrimitivesComponents/Extensions/Gemstone+Localized.swift`, Android `ui/localization/GemstoneText.kt`. A new title is a case there, never a per-feature mapper. A title that interpolates a value stays app-side (`Explorer` carries the explorer's name and the app composes "View on …").
4. **One builder renders it, so a screen adds no rendering.** iOS `GemListRowView(row:)` in `PrimitivesComponents` and Android `GemListRowView(row:, listPosition:)` in `:ui` take the Core row and own everything it needs — the list-row container, the copy and its toast, opening the link, the loading spinner, and the info button. A row that has an explanation carries a `GemInfoTopic`, and `GemInfoTopic::sheet(platform)` composes its sheet — the title and description keys with their finished arguments, the image, and the action (a docs link, buy, acquire or continue) — so each app maps one `GemInfoSheet` and wires only the action closure. iOS reports the topic through `GemListRowView(row:onInfo:)` for the screen to present, and Android opens the `InfoSheetEntity` itself. A confirm error composes its sheet through `GemConfirmErrorInfo::sheet(platform)`, which keeps the topic that every row carries small. The groups around the rows come from iOS `GemGroupSections(rows:)` and Android `gemGroupRows`, so a screen is then:

```swift
List {
    GemGroupSections(rows: model.sections) { row in
        GemListRowView(row: row)
    }
}
```

```kotlin
LazyColumn { gemGroupRows(sections) }
```

Rich rows stay outside: the transaction header, swap progress, asset, wallet and validator rows have their own layout on both apps and keep their own records ([a row that a screen only ever draws one way](#a-row-that-a-screen-only-ever-draws-one-way-keeps-its-shape-app-side)). The test is whether the row is a title with a value — if it is, it is a `GemListRow`. Adding a per-screen row enum, a per-feature title mapper or a second `switch` over the row in a scene is the regression this replaces.

### Three row families, and which one a list belongs to

Rows divide into three families. Getting the family right is most of the design work for a list.

**1. Plain rows — one shared `GemListRow`.** A title from a fixed vocabulary plus a value, an amount, a link, a web page, a switch, a picker, an icon, an address, a loading placeholder or an error. One type, one renderer per app, no per-screen code. This is the default; reach for it first.

A row that acts carries what the act needs, and Core decides it: `Url` says whether the page opens in the app or hands off to the system (`GemUrlTarget`), `Link` names an in-app destination, `Toggle` carries its state and `Picker` the selected value. `Wallet` carries `SelectWallet` only when there is another wallet to pick, so the WalletConnect review screens draw their whole details section from `connection_proposal` and `authentication_preview` and decide nothing about whether the wallet can change. What the app keeps is two maps keyed by the shared `GemListRowTitle` — one to a destination, one to an action — plus the callbacks the builder takes (`onSelect`, `onToggle`). A screen never re-titles or re-icons a row; a value only the device knows (an app version, a wallet count, the biometry name, a localized period) is passed *into* Core, which decides whether the row exists and what it holds.

**2. Shared rich rows — one record per family, reused by every list that draws that family.** An asset row and a transaction row are heavy (an icon with a badge, a title that may be the asset or its network, a subtitle that may be a price, a network name or a counterparty, a two-line trailing value) and they appear on many screens, so each is one record that all of those screens read:

| Family | Record | Lists that read it |
|---|---|---|
| Asset | [`GemAssetItemRow`](../core/gemstone/src/services/assets/model.rs) | wallet, network assets, search, select asset, buy, price alerts, perpetual markets and positions, fee assets |
| Transaction | [`GemTransactionRow`](../core/gemstone/src/services/transactions/model.rs) | activity, asset details, perpetual position |
| Wallet | [`GemWalletRow`](../core/gemstone/src/services/wallet/model.rs) | wallets list, wallet detail, confirm sender |
| Validator | [`GemValidatorRow`](../core/gemstone/src/services/stake/model.rs) | stake, earn, delegation |
| Balance | [`GemBalanceRow`](../core/gemstone/src/services/balance/model.rs) | asset details, address details |

A shared rich row lives with the service that owns its domain, not in `models/list.rs`, because its payload is that domain's type (`Asset`, `TransactionId`). The rich record does not contain a `GemListRow`: a plain row's title is a case of `GemListRowTitle`, while an asset or transaction row's title is data the row carries. A plain section can still hold one rich row, which is what `GemListRow::Wallet` does on confirm and sign-message. What a rich row reuses is the smaller shared pieces — `GemFormattedNumber` for an amount, `GemCopy` for a copyable value, `GemListRowTitle` for a labelled sub-field, `GemLoadState` for its list's state.

A `Gem…Row` record carries **one row's data**. Which fields a shared row shows on a given screen is a different decision and a different type, named `…Style` and never `Row`: [`GemAssetRowStyle`](../core/gemstone/src/services/assets/model.rs) says whether the asset row titles itself with the asset, its canonical name or its network, whether it repeats the symbol, and what its subtitle and trailing hold. The app keeps the store record (the generated `AssetData`) and passes it with the currency to `asset_list_rows` with the style of the flow it is in (`GemSelectAssetFlow.row_style`), or to `wallet_asset_rows` for the wallet lists, which applies the wallet style in Core. Both return [`GemAssetItemRow`](../core/gemstone/src/services/assets/model.rs): the icon, a title with an extra, a subtitle with an extra and a trailing `Value`, `Toggle`, `Copy` or `None`, each text a `GemLocalizedText` with its `GemValueTone`, plus `masks_balance` for the rows the balance privacy switch hides. Price alerts, perpetual markets, positions and orders being opened, and fee assets return the same record next to their identity, so each app draws every asset-like list with one renderer. Pin and the account address stay on the app record; the app never re-declares the style enums.

**3. Per-screen rich rows — one screen, one layout.** The transaction header, swap progress and the confirm recipient row are drawn one way on one screen, so the record stays with that screen ([a row that a screen only ever draws one way](#a-row-that-a-screen-only-ever-draws-one-way-keeps-its-shape-app-side)). If a second screen starts drawing it, it has become family 2 and moves.

The questions, in order: is the row a title with a value (family 1)? Does more than one list draw this shape (family 2)? Only then does it stay with its screen (family 3). A per-screen enum for a family-1 row, or a second copy of a family-2 record, is the regression to watch for.

### A screen of groups is one `GemGroupList`

`GemGroup` is the one section type Core returns. A screen that shows titled groups of rows with a load state returns one `GemGroupList`, and a fixed screen returns its `Vec<GemGroup>` on its record; neither declares its own section or list records. UniFFI has no generics, so the row families a group can hold are cases of one enum, `GemListItem`: `Row` is the plain row, and the others are the families that moved onto it:

```rust
pub enum GemListItem {
    Row { row: GemListRow },
    Currency { row: GemCurrencyRow },
    Validator { row: GemValidatorRow, is_selected: bool },
    Connection { connection: GemConnection },
    PriceAlert { item: GemPriceAlertItem },
    Recipient { row: GemRecipientRow },
    TransactionDetail { item: GemTransactionDetailItem },
    Node { row: GemNodeRow },
    Explorer { row: GemExplorerRow },
}

pub struct GemGroup {
    pub id: Option<String>,
    pub title: Option<GemLocalizedText>,
    pub footer: GemListSectionFooter,
    pub items: Vec<GemListItem>,
}

pub struct GemGroupList {
    pub groups: Vec<GemGroup>,
    pub phase: GemListPhase,
}
```

Core decides which groups exist, their order and titles, what each item holds, which one is selected, and the phase. A group that comes and goes carries a stable `id` (the asset id, the wallet id, or the fixed title) because two groups can share a display name — two tokens called USDC on different networks — and both apps key their sections by it. A fixed screen's untitled groups have no id and are keyed by position, so the bindings never make `GemGroup` `Identifiable`. A title is `GemLocalizedText`: `SectionTitle { title }` for the fixed vocabulary in `GemListSectionTitle`, `Text { text }` for a name such as a wallet's. A fixed title that has an icon (Pinned, Contacts, My Wallets, View Wallets on the recipient screen) maps it once in `Gemstone+Style.swift`, and `GemGroupSections` draws it beside the header; Android headers are text only. The currency picker is the reference: `GemCurrencyService::list` returns the Recommended and All groups, each dropped when the search leaves it empty, and an empty search-results phase when nothing matches:

```rust
let groups = rules::groups(currency, locale, &query, &localized_names, &rated);
Ok(GemGroupList {
    phase: GemListPhase::local(!groups.is_empty(), empty_state(GemEmptyStateKind::SearchResults)),
    groups,
})
```

Each app draws it with one builder — iOS `GemGroupListView` in `PrimitivesComponents`, Android `LazyListScope.gemGroupList` in `:ui` — which owns the group headers and footers, a stable identity per item, the empty state and the error row. Its item view draws plain rows and the picker families (currency, validator); a family that one screen draws with its own interactions (connection, price alert, recipient, transaction detail, node, explorer) is drawn in that screen's slot, and the item view lists it as drawn there, so a new family is a decision in one switch. A picker uses it whole and maps the selected item to its action:

```swift
GemGroupListView(list: model.list, onSelect: onSelect)
    .searchable(text: $model.searchQuery)
```

```kotlin
LazyColumn(state = listState) {
    list?.let { gemGroupList(it) { item -> when (item) { is GemListItem.Currency -> onSelect(item.row) } } }
}
```

A screen whose rows carry their own interactions — swipe to delete, navigation, a leading row of buttons — places the groups part alone, iOS `GemGroupSections(groups:item:)` and Android `gemGroups(groups) { item, position -> }`, inside its own list, and keeps its own phase layout. A screen of plain rows uses their row forms, iOS `GemGroupSections(rows:row:)` and Android `gemGroupRows(groups, onSelectAddress, onSelect)`. The connections and price alerts screens do this:

```swift
GemGroupSections(groups: list.groups) { item in
    if case let .priceAlert(alert) = item {
        NavigationLink(value: model.chart(alert)) {
            PriceAlertItemView(item: alert, onDelete: onDelete)
        }
    }
}
```

The group list is for lists of groups. A flat list that relies on its platform's edit-mode delete (contacts), a block layout whose sections are an order of different blocks (stake, earn, perpetual markets), a grid (NFTs), and the speed-critical windowed lists (wallets, wallet assets, transactions) keep their own records.

Moving a screen onto the group list deletes its `…Section` and `…List` records, its section-kind enum and both apps' title mappers for it, and its own phase switch; adding a per-screen section type or a second phase switch is the regression this replaces.

### A status is a plain row, never a screen's own view

A row whose value is a named outcome — a transaction's state, a delegation's state, an asset's, a collectible's or a dapp's verification — is family 1. Core returns it inside the screen's sections as a `GemListRow` that carries the outcome, never as a bare enum on the screen record for the app to turn into a row:

```rust
GemListRow::Label { title: GemListRowTitle::Status, text: GemLocalizedText::TransactionState { state }, tone, info, progress }
GemListRow::Verification { title: GemListRowTitle::Status, status: VerificationStatus::Unverified, info: Some(GemInfoTopic::AssetStatus { status }) }
```

`Label` is an outcome drawn as text in a tone; `Verification` is one that also draws a status badge. Core decides whether the row exists (a verified asset has none, a dapp review always has one) and whether it explains itself (`info`). Each app maps a case once, in the shared files — the label in `Gemstone+Localized.swift` and `GemstoneText.kt`, the colour and badge in `Gemstone+Style.swift` and `GemstoneStyle.kt` — and every screen draws the row with `GemListRowView`, so the same outcome looks the same on every screen and its info sheet opens the way the transaction status row's does.

The regression to catch: a view model that exposes a status title, text style or image mapped from a Core enum; a per-feature status view or list item; an accessory a scene draws beside a `ListItemModel` from a Core value; or a Core enum that restates a primitive's cases (a verification level beside `VerificationStatus`). Each one makes the decision per screen and per platform, and the screens drift — the same suspicious outcome ends up a tinted vector on one screen and a bundled badge on the next.

### A screen's load state is one Core state, and a failed refresh keeps what is shown

The apps agree on what a screen in flight looks like: `StateViewType` on iOS and `StateViewType` in `ui-models` on Android both read `noData | loading | data | error`. When each case applies — whether a pull-to-refresh that fails wipes the rows the user is reading or leaves them — is a product decision, so it crosses as Core state.

[`models/state.rs`](../core/gemstone/src/models/state.rs) holds the shared pair. `GemLoadState` is the one enum every screen uses, with the same four cases as the apps' own:

```rust
pub enum GemLoadState {
    NoData,
    Loading,
    Data,
    Error { error: GemServiceError },
}
```

UniFFI has no generics, so the state cannot carry the payload across the FFI the way `StateViewType<T>` does; the record holds the state beside the value it loaded. `GemLoad<T>` is the Rust-side generic that keeps the two together and owns the transition, so no feature writes that rule again:

```rust
pub struct GemLoad<T> {
    pub state: GemLoadState,
    pub value: T,
}

impl<T: Clone + Default> GemLoad<T> {
    pub fn loading() -> Self
    pub fn data(&self, value: Result<T, GemServiceError>) -> Self
}
```

`data` is the decision: a fetch that succeeds replaces the value, a fetch that fails keeps a value already on screen, and only a screen with nothing to keep shows the error. A screen therefore hands its record back for the next load — `refresh(details)`, not `refresh(chain, address)` — so Core decides what survives a failure. Never re-derive the previous value from the sections the app is rendering: that is the same decision read backwards out of the UI.

A list whose rows come from a store query rather than a Core record — the activity list, the asset transactions — hands its load state, whether it has rows and its empty state to the one shared Core call, which returns a `GemListPhase`: `Rows`, `Empty { state }` with the empty state to show, or `Error { error }` when the load left nothing to show (`list_phase(state, has_rows, empty)`). It passes the flag, never the rows: the phase only asks whether there are any, and sending a whole list across the FFI on every render to answer that is the cost this boundary must not pay. A list whose empty state never changes reads it once with `empty_state(kind)`; no list gets its own wrapper around `list_phase`. Its refresh is told nothing about the screen and returns the sync's own outcome (`GemLoadState::of`): rows already on screen stay, with no error, and an error takes the place of the empty state, drawn as the shared error row (`GemListRow::Error` on Android, `ListItemErrorView` on iOS). The scene switches over the phase; it never tests emptiness or the load state itself. A list read only from the store builds its phase with `GemListPhase::local`, and a list that shows nothing until its first sync answers returns `GemListPhase::once_loaded`, which is `None` until then (the stake delegations and earn positions).

```rust
#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
pub enum GemListPhase {
    Rows,
    Empty { state: GemEmptyState },
    Error { error: GemServiceError },
}
```

`GemLoadState` is the only shape for these four answers. A screen that needs `Loading | Data | Failed` has not found a fifth case, it has restated this enum, and the four ways it crosses are all on `GemLoadState`: `of` builds it from a `Result`, `into_result` reads it back, `refreshed` folds a sync into what the screen shows, and `data` on `GemLoad<T>` makes the transition. Each app turns it into the state its views already take, once: `GemLoadState.stateViewType(_:)` on iOS, the row builders on Android; a list takes its `GemListPhase` instead.

### One copy model for every address, phrase and key

Copying is the same three-part answer everywhere: the value that reaches the clipboard, the shortened value the toast shows, and what kind of secret it is. A per-call-site `isSensitive` flag is how a screen copies a private key without marking it sensitive, so the kind decides it.

```rust
// models/copy.rs
pub enum GemCopyKind {
    Address { chain: Chain },
    Plain,
    SecretPhrase,
    PrivateKey,
}

impl GemCopyKind {
    pub fn is_sensitive(&self) -> bool { ... }
}

pub struct GemCopy {
    pub kind: GemCopyKind,
    pub value: String,
    pub display: String,
}
```

Core shortens the address (`address_copy` calls `format_address`), so the toast text is not formatted twice. Each app maps `GemCopy` once — `GemCopy.copyModel` on iOS, `ClipboardManager.setCopy` on Android — and a row that offers copying carries the model rather than the pieces. Every copy and Paste goes through one clipboard per app, iOS `Clipboard` and Android `rememberClipboard()`, whose Paste plays the Error [haptic](PRODUCT.md#haptics) when the clipboard is empty, so a screen never touches the system clipboard itself.

### A row that a screen only ever draws one way keeps its shape app-side

`GemAssetRowStyle` carries the layout because the same asset row is drawn four ways: the wallet list prices it, select-asset names its network, manage-tokens toggles it, receive copies it. The choice varies, so Core makes it once and both apps switch on `subtitle` and `trailing`.

The rows that do not vary keep their shape in the app. The transaction header and the swap progress row are drawn one way on one screen, so their records carry the finished values and the slot each value lands in stays in the view: a layout enum that every row carried would add redundant per-row payload and type surface without settling a variable decision — the cost [Keep the crossings few](#keep-the-crossings-few) warns about, paid for a decision no one is making twice. A row that draws another row's slots is not one of these: a perpetual market, a position, a price alert and a fee asset fill the asset row's slots, so they return `GemAssetItemRow` and share its renderer.

The test is whether the same row is drawn differently somewhere: if it is, the shape is a choice and belongs in the record; if it is not, it is layout and belongs in the view.

### A row is projected from its value, never fetched from a service

`walletRow(wallet)`, `walletSections(wallets, currentWalletId)`, `secretPhraseRows(wordCount)`, `transactionRows(transactions)` and `emptyState(input)` are pure functions of the value, so they are exported as functions, not hung off a service. Reading a row must never require a service the screen does not otherwise have — that is what forces a second service into a view model, a row to be passed down as a constructor argument, or a factory to call `service.walletRow(...)` at the composition root: a projection dressed up as a dependency. This is the one exception to [no trivial exports](#no-trivial-exports): a projection has no owner to be a receiver on, because the value it projects is a remote record and Rust allows no inherent `impl` for it. A list projection takes the slim record its rows read, not the full domain record: `walletSections` takes `WalletListItem`, which the apps read from the wallets table alone, so a thousand wallets cost one table read and one Core call per change and no accounts cross FFI.

A view model that already owns the screen's service still asks that service for anything the *screen* decides. The line is whether the answer depends on state the service holds.

### The row carries the whole answer; the view model only reads it

Once Core owns the row, the app-side model has nothing left to decide. `GemWalletRow` carries `id`, `name`, `subtitle`, `placeholder`, `showsWatchBadge`, `isPinned`, `isCurrent`, `hasAvatar` and `imageUrl`, and each app draws it directly: iOS `GemWalletRow.listItem` builds the `ListItemModel` that `WalletListItemView` draws, Android `WalletItem` takes the row itself, and the avatar image comes from the style mapper on both. Where a model still stands between the row and the view, it is [the row and nothing else](#an-app-row-model-stores-the-row-and-nothing-else).

Two things a record cannot carry are a localized string and a bundled image asset, and both have one home per platform.

**Every Core case that becomes localized text maps in the app's mapper file** ([one mapper per app](#one-mapper-per-app-names-every-core-key-it-renders)): Core returns the case, the file returns the string. Never push the app's string catalog into Core through a foreign localizer — that trades a maintained translation for an FFI crossing per row. Text Core composes itself, such as a default wallet name, is a `GemLocalizedText` case (`WalletDefaultName { index }`) that the mapper renders like any other.

**A Core case that becomes a bundled image maps in the module's style mapper**, beside the colours: `GemEmptyStateImage.image` in iOS `Gemstone+Style.swift` and `GemEmptyStateImage.image()` in Android `style/GemstoneStyle.kt` are that mapping, one place per platform, read by every screen.

### A details screen gets a details record, not a row plus the object it came from

A row is shaped for a list, and a details screen of the same value always needs more: the identity it navigates with, the state it gates on, the one address it shows. Holding the row *and* the domain object it was projected from is how that extra arrives in an app, and it makes both sides answer the same question — the app reads `wallet.accounts` while Core already knows whether there is a single account to show. The details record carries the row and the rest of the screen's answers:

```rust
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GemWalletDetails {
    pub row: GemWalletRow,
    pub secret_kind: Option<GemWalletSecretKind>,
    pub show_secret: Option<GemLocalizedText>,
    pub address: Option<GemAddressRow>,
}
```

Both screens read the record itself, and neither keeps the `Wallet` for anything the record answers:

```kotlin
val details: StateFlow<GemWalletDetails?> = walletQuery(walletId)
    .mapLatest { wallet -> wallet?.let { service.walletDetails(it.toGem()) } }
    .stateIn(viewModelScope, SharingStarted.Eagerly, null)
```

```swift
if let secretKind = model.details.secretKind, let showSecret = model.details.showSecret {
    Section {
        NavigationCustomLink(with: ListItemView(model: ListItemModel(title: showSecret.text)), action: onShowSecret)
    } header: {
        Text(secretKind.title)
    }
}
```

`GemTransactionRow` and `GemTransactionDetailRows` are the same split for one value: the list row and the details record each carry the transaction's id, asset, type, direction, state and creation date, so neither screen needs the `TransactionExtended` beside it.

### A screen derives its record once and passes it down

Derive a shared screen record once per render and pass it down. Each derivation copies the inputs and result across FFI, even when the native call itself is cheap. A small pure projection used in one place can run inline. Here several views share the same details.

```swift
public var body: some View {
    let details = model.details
    return List {
        ValueHeaderView(model: model.assetHeaderModel(details))
        if details.state.showsBanners { ... }
    }
    .navigationTitle(details.title)
}
```

A view model getter that derives the record itself — `var title: String { details.title }`, `var showsBanners: Bool { details.state.showsBanners }` — looks free and is not: every getter the body reads crosses again, a dozen crossings per pass on a screen like this one. Helpers that would derive the record again take the already-derived value instead. A getter that only reads a field from an existing record does not cross FFI; retain it when it provides a useful native model interface. Deriving inside an action (`onTogglePriceAlert`) is fine — that is one crossing per tap, not per frame.

On Android, derive a shared record once per emission in the view model’s flow and collect it in Compose. A small pure lookup such as the network name for one chain can run directly in composition.

```kotlin
val uiModel = combine(chainAssetInfo, session, banners, priceAlerts, ::uiModel)
    .flowOn(ioDispatcher)
    .stateIn(viewModelScope, SharingStarted.Eagerly, null)
```

First derive once and pass the result down. Reuse a list projection until its source changes. Add memoization only for measured expensive repetition, with a complete input key and an owner that invalidates it; do not add a cache to hide repeated getters or maintain a second writable view state.

### Sections, actions and destinations are records too

A row is not the only choice a screen makes, and the other three recur often enough to have the same answer.

**Which sections show, and which empty state.** A screen that splits one list into positions, pinned, recents and results decides that split from the rows it observed and whether a search is running, and returns the sections with the list's phase. Left in the apps it becomes four booleans on each side that drift one at a time. The app hands the rows' ids, not their counts, so nothing is counted twice.

```rust
#[uniffi::export]
impl GemPerpetualMarketSession {
    pub fn view(&self, position_ids: Vec<String>, pinned_ids: Vec<PerpetualId>, market_ids: Vec<PerpetualId>, recent_asset_ids: Vec<AssetId>) -> GemPerpetualMarketView { ... }
}
```

**Which row is which.** A section or row a list draws carries an `id` from Core: the entity's id for a wallet, transaction or delegation, or the slot's name for a details row (the transaction details' groups and their `GemTransactionDetailItem`s use `"details"`, `"date"`, `"fee"`, `"explorer"`). It stays the same while the row's values change and while other rows appear or disappear. Neither a row's position nor its printed value can promise that, so neither app derives identity from them. `just generate-models` makes every record Gemstone declares with a non-optional `id` field `Identifiable` on iOS, in the `Gemstone` module itself (`Gemstone/Sources/Gemstone/IdentifiableRecords.swift`), and Android keys lazy items by the same `id`.

**Which actions the screen or row offers.** Core returns the list of available actions as cases; the app renders each case as its own button. `GemStakeActionItem`, `GemHeaderButtonKind`, `GemAssetAction` and `GemFiatButtonAction` are this shape. An app that assembles the action list itself is deciding what the user is allowed to do, on its own, twice.

**What a tap means.** The destination of a row is Core's answer — `GemSelectRowAction`, `GemDelegationDestination`, `GemAcquireOption`, `GemAssetBannerDestination` — and performing it is the app's, with the app's own route type per [navigation values are app types](#navigation-values-are-app-types). Core says *open the validator*; the app decides that means pushing `DelegationValidator`. A destination that opens a link carries the link, so a screen never has to pair a tap answer with a separate URL field or read one beside its own per-event switch: `GemAssetBanner.destination` is that shape. A screen gets only the destinations it can open: the wallet screen's `GemWalletBannerDestination` holds no stake, activation or perpetuals case, so neither app routes a banner destination it would have to ignore.

**A limit comes with its answer.** When Core hands back a limit, it also answers what the limit implies, or each app invents the comparison against a different count. `GemWalletSearchLimits` carries `assets`, `perpetuals` and `nfts` and answers `has_more_assets(count)`, `has_more_perpetuals(count)` and `has_more_nfts(count)`. A limit that only names a number is half an answer.

### A screen whose state changes is a session

A screen that only reads gets a record. Use a **session** when several user events share domain state and transition rules: an immutable record, event methods that return its next value, and one derived view state. A text field, one selection, navigation state or a secure-setting mirror alone does not need a session; retain a pure projection such as `GemAmountEntry` when it already answers the screen. The fiat example below demonstrates a flow that benefits from a session.

```rust
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GemFiatSession {
    pub quote_type: FiatQuoteType,
    pub buy: GemFiatOperation,
    pub sell: GemFiatOperation,
    pub available: GemBigUint,
}

#[uniffi::export]
impl GemFiatSession {
    pub fn on_amount_changed(&self, amount: String) -> GemFiatSession { ... }
    pub fn on_quote_results(&self, results: GemFiatQuotesResult) -> GemFiatSession { ... }
    pub fn view_state(&self, asset_price: Option<f64>, is_url_loading: bool) -> GemFiatViewState { ... }
}
```

The view model's whole job on an event becomes one line, and every decision the screen makes — which phase it is in, whether the button is enabled, what the amount check says — is one Rust test away instead of two app tests that can disagree.

```swift
var type: FiatQuoteType {
    get { session.type }
    set { session = session.onTypeChanged(quoteType: newValue.toGem()) }
}
```

```kotlin
fun setType(type: FiatQuoteType) {
    session.update { it.onTypeChanged(type.toGem()) }
}
```

This is as far as a view model should move into Core, and the limits are the point:

- **The session is pure.** No `await`, no store, no clock, no network. Work that needs those is a service call the app makes, and its outcome re-enters through an event. A session that could block is a service wearing the wrong name.
- **What the session cannot know is an argument to `view_state`, not stored state.** The asset price and whether a URL is opening are the app's facts, so they are parameters. That keeps the session a function of its own events and keeps its tests free of setup.
- **One `view_state` call returning one record.** Ten getters are ten crossings per render; one record is one, [derived once and passed down](#a-screen-derives-its-record-once-and-passes-it-down).
- **A `Record`, not an `Object`.** Value semantics let a state flow skip an unchanged state and let a Rust test assert a whole screen state as one literal.
- **One session per screen**, the same rule as [one Core service per screen](#7-at-most-one-core-service-observed-reads-are-queries). A view model holding two sessions is describing two screens.

Core has no observation primitive and no lifecycle, which is why the reactive half stays in the app. The view model owns the task, the debounce, the cancellation and the navigation; the session owns the answers.

**Async outcomes identify the request that produced them.** Core validates whether the request still applies before changing domain state, including failures. Native cancellation saves work but does not establish freshness. Reuse the owning request/input type; introduce a generation only if overlapping identical inputs require it. [Fiat result acceptance](../core/gemstone/src/services/fiat/session.rs) and [swap result acceptance](../core/gemstone/src/services/swap/session.rs) are the existing examples. The shape a service-backed load takes: the service returns a result carrying the request it answers, [`GemLoadState`](#a-screens-load-state-is-one-core-state-and-a-failed-refresh-keeps-what-is-shown) and the value it loaded — [`GemPortfolioResult`](../core/gemstone/src/services/portfolio/session.rs), [`GemRewardsResult`](../core/gemstone/src/services/rewards/model.rs) — and the session folds it with `on_result`, which drops an answer for a selection the screen has moved past and hands the rest to `GemLoad::data`. A per-screen `Loaded | Failed` enum beside that state is a second answer to a question `GemLoadState` already answers. The view model is then two lines and holds no cancellation flag of its own:

```swift
func refresh() async {
    let result = await service.refresh(walletId: selectedWallet.id.id)
    session = session.onResult(result: result)
}
```

Never pre-assign a freshly loading record and pass it back in as the shown state: that throws away the rows a failed refresh is supposed to keep. [Performance](PERFORMANCE.md) requires rejecting obsolete wallet, asset and quote results. `GemChartSession` carries its request identity the same way; AUD65 adds the currency event.

### A screen's state is one phase enum, never a bag of flags

`is_loading`, `error` and `data` describe eight combinations, half of them nonsense. Core collapses them into one enum with one variant per screen the user can actually see, and each app switches over it exhaustively.

```rust
#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
pub enum GemChartPhase {
    Loading,
    Data { data: GemChartData },
    NoData,
    Failed { error: GemServiceError },
}

impl GemChartService {
    pub fn view_state(&self, session: GemChartSession, input: GemChartInput) -> GemChartView {
        GemChartView {
            period: session.period,
            phase: session.phase(input.asset_price()),
            is_refreshing: session.is_refreshing,
            sections: rules::chart_sections(..),
        }
    }
}
```

```swift
var chartState: StateViewType<GemChartData> {
    switch view.phase {
    case .loading: .loading
    case let .data(data): .data(data)
    case .noData: .noData
    case let .failed(error): .error(error)
    }
}
```

```kotlin
val chartUIState = combine(session, view) { session, view ->
    ChartUIState(
        period = session.period.toPrimitives(),
        chart = when (val phase = view?.phase) {
            null, GemChartPhase.Loading -> StateViewType.Loading
            is GemChartPhase.Data -> StateViewType.Data(phase.data)
            GemChartPhase.NoData -> StateViewType.NoData
            is GemChartPhase.Failed -> StateViewType.Error(phase.error.errorText().text(context))
        },
    )
}
```

The chart data carries its bounds, date style and plotted window (`start` to `end`, the room after the newest point included), `GemChartData.index_at(fraction)` answers which point a finger is on, and `GemChartData.selection(index)` answers the header and date for it, so neither view keeps a chart model of its own. The candle chart answers the same two questions, carries its settled price-axis levels and labels each time tick with its own format, so an app maps the window onto the plot width, reports every gesture as a fraction of that width, and renders without deriving axis values through FFI on each frame.

Four rules keep the collapse honest:

- **The phase has one source of truth.** A chart session derives its phase from the canonical loaded chart, last error and loading facts. A session that stores a canonical phase instead must not also store equivalent independent flags. Do not add a second representation of the same state.
- **Empty is not a failure.** `NoData` is its own variant, so a series with one point renders the empty state instead of an error, and neither app has to guess from an `Option`.
- **A progress flag that coexists with content is a field, not a variant.** A refresh happens *while* data is on screen, so `is_refreshing` sits beside the phase; anything that replaces the screen is a variant.
- **Everything the phase needs is inside the session.** The chart session carries its display currency because the phase cannot be computed without it, so no caller supplies a currency. The observed price record (`GemChartInput`: the asset, its stored price, market, alerts and links) is the one `view_state` argument: the session cannot read the store, and a price older than the last chart point leaves the header where it is. The service answers the phase and the market, alert and link sections from that one record in one `GemChartView`, converting the market with the rate the session holds, so the sections never run on a second async path beside the chart. A `view_state` that takes what the screen already asked Core for is a parameter the session should own. The pinch zoom and pan are session state for the same reason: the drawn window cannot be computed without them, `on_zoom` and `on_pan` clamp against the points the session holds, and a new period starts unzoomed by construction.

The app switches and stops. No `if isLoading` ahead of the switch, no `default:` inside it: the exhaustiveness is what makes a new variant a compile error on both platforms instead of a blank screen on one.

### The apps hold one value per fact too

Presentation and in-flight state stay in the app, and they follow the same rule as the phase: values that can never hold together are one optional enum, and independent facts stay separate fields.

- **A screen's sheets are one optional type.** Each sheet is a case of `isPresentingSheet: XSheetType?` on iOS, presented with one `sheet(item:)`, or of one `rememberSaveable` enum on Android. Only `nil` closes it: a `Bool?` set to `false` is still non-nil and still reads as presented.
- **A sheet's header buttons always mean the same thing.** The user-facing rule is [Sheets](PRODUCT.md#sheets): X on the left closes and saves nothing, the checkmark on the right saves and closes, and a list opened from inside a sheet is a page of that sheet, never a second sheet, with a back arrow in the X's place. A sheet that is only a list to pick one row from has no checkmark: the tap hands the pick over and closes the sheet, through `onFinishSelection` of `SelectableListNavigationStack` on iOS and `onSelect` of the sheet on Android. In any other sheet a pick is a draft: the session holds what is saved, the sheet shows the draft Core answers for it, and only the checkmark hands it over; opening or closing the sheet drops it. Android draws all three with `DialogBar` through the `title`, `onBack`, `onConfirm` and `actions` of `ModalBottomSheet`, keeping the page in a `rememberSaveable` enum; iOS uses `ToolbarDismissItem`, `ToolbarConfirmItem`, `ToolbarClearItem` and `navigationDestination`. `SwapDetailsBottomSheet` and `SwapDetailsView` are the pair to copy.
- **An action in flight is one flag, owned by the action.** The action checks it before it starts and clears it on a failure the user can retry; a success that closes the screen leaves it set, so the result cannot be sent twice. Resetting the input never clears it, because the work it guards is still running. `SignMessageSceneViewModel` and `SignMessageViewModel` hold the same flag on both apps.
- **Independent facts stay fields.** An alert for an async failure, a progress flag beside content and a run-once guard answer separate questions. Folding the alert into the sheet type would let an error close a sheet the user opened.

```swift
enum PreferencesSheetType: Identifiable {
    case leverage
    case marginType
    case takeProfit
    case stopLoss

    var id: Self { self }
}

var isPresentingSheet: PreferencesSheetType?
```

`PreferencesSceneViewModel` held four `isPresenting…Picker` Bools that could all be true at once; the enum leaves no such state to represent.

### A number crosses as a value and a style, never as a string or a callback

The precision ladder, the adaptive rule and its constants (`0.99`, `1e-10`, `100_000`, `0.1`, `0.0001`), the currency form of the adaptive rule (at least two places, so `$0.90` never reads `$0.9`), the fiat-pins-to-two-places rule and the dust threshold are decisions, and they live in Core: `GemCurrencyStyle::precision`, `adaptive_precision`, and for a `ValueStyle` the `number_formatter::precision` functions `value`, `abbreviates_value` and `is_value_dust`. A perpetual price is the exception: it reads in its provider's places for the market, never the currency ladder. `perpetual::rules::display_price` takes the market's asset, whose chain names the provider and whose decimals are the market's size decimals, so a screen passes that one asset rather than the market and its decimals. Both apps take the display Core builds with `GemFormattedNumber::amount` and render it with their own locale formatter. What is left is the numbers themselves: a row that carries a bare `f64` still leaves each app to pick the style.

Two mechanisms are tempting and both are wrong.

**Do not export a formatter as a foreign trait.** A currency formatter the apps implement would let Core call back for every number, and a view state with fifty rows and three numbers each becomes a hundred and fifty reverse crossings inside one call — the most expensive direction there is, against the rule above. It also makes a session impure, so a screen's state can no longer be asserted as one literal in a Rust test.

**Do not return a finished string either.** Core's formatter is not locale-aware, so a Core-formatted amount regresses every locale that groups or separates differently.

**A number crosses as its value plus the style that decides how precisely it reads.** Core owns the choice; the app owns the rendering, with one small renderer per platform and no crossing per number.

```rust
#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
pub enum GemNumberUnit {
    Currency { code: String },
    Symbol { symbol: String },
    Percent,
    Plain,
    Multiplier,
}

#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
pub enum GemNumberDisplay {
    Number { precision: GemPrecision },
    Abbreviated,
    BelowThreshold { threshold: f64, places: u32 },
}

#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
pub enum GemNumberNotation {
    Plain,
    Signed,
    Parenthesised,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum GemValueTone {
    Plain,
    Neutral,
    Positive,
    Warning,
    Negative,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GemFormattedNumber {
    pub value: f64,
    pub unit: GemNumberUnit,
    pub display: GemNumberDisplay,
    pub notation: GemNumberNotation,
    pub tone: GemValueTone,
    pub rounding: GemNumberRounding,
}
```

The style is resolved when the record is built, not carried for the app to re-ask: `GemFormattedNumber::currency` and `GemFormattedNumber::amount` take the value and a `GemCurrencyStyle` or `ValueStyle` and settle the precision, the abbreviation and the dust cut once. The app reads `display` and renders with `NumberFormatter` or `DecimalFormat`, so rendering the returned numbers adds no further formatter crossings; producing the view state still crosses FFI once.

**A number's sign, its enclosure and its tone are decisions too, and one field each.** `notation` says whether the rendered digits get a forced `+`, get wrapped in parentheses, or neither — three mutually exclusive cases, not two booleans the app can combine into a fourth that means nothing. `tone` says whether the number reads as plain text, as a signed quantity that happens to be zero, as up or down, or as a warning: a price is `Plain` however it moves, a delta is coloured by its sign. Deriving the tone app-side from `value > 0` lets the two apps colour the same headline differently, so the record answers it and each app maps the cases to its own palette, once, in its module's style mapper.

```swift
extension GemValueTone {
    public var color: Color {
        switch self {
        case .plain: Colors.black
        case .neutral: Colors.gray
        case .positive: Colors.green
        case .warning: Colors.orange
        case .negative: Colors.red
        }
    }
}
```

```kotlin
@Composable
fun GemValueTone.color(): Color = when (this) {
    GemValueTone.PLAIN -> MaterialTheme.colorScheme.onSurface
    GemValueTone.NEUTRAL -> MaterialTheme.colorScheme.secondary
    GemValueTone.POSITIVE -> MaterialTheme.colorScheme.tertiary
    GemValueTone.WARNING -> pendingColor
    GemValueTone.NEGATIVE -> MaterialTheme.colorScheme.error
}
```

A row or view state carries `GemFormattedNumber`, never a bare `f64`. The adaptive rule, the abbreviation threshold and the dust cut live once, in Core, with tests that fail if a constant moves.

**Exact quantities retain exact transport.** `GemFormattedNumber` uses `f64`; it is suitable for approximate display quantities, not full-precision balances, approval limits or transaction-critical atomic amounts. Those remain `GemBigInt`/`GemBigUint` with decimals and the existing display policy, as R86 records. Do not introduce precision loss just to reuse a shared row. Counts, indices, timestamps and timeout inputs need a display wrapper only when they are actually rendered.

Currency symbols and placement come from the platform's locale renderer. Shared templates such as `GemAssetRate::text` take locale-rendered pieces and labels. Storage/input values (`GemPriceUpdate`, `GemAssetDetailsInput.price`) do not need display wrappers; existing finished text is not precedent for locale-sensitive quantities. Fiat suggestions and rewards counts already cross as `GemFormattedNumber`.

### An app row model stores the row and nothing else

A row model that copies `url`, `host` and `isSelected` out of a Core record is a partial twin: the copy has to be maintained, and a field added in Core reaches the screen only after someone widens the copy. Hold the record and read through it. A model still earns its place when it owns something the record cannot — formatting that depends on locale or user preference, a binding, a bundled asset, or a join to app-side data — but one stored property is the whole of it. No view protocol forces a model per record: a shared view takes the Core record, or the one `ListItemModel` or `ValueHeader` a mapper extension builds from it, so a model that would only pass fields through is not written.

The test is what the model carries that the record cannot, not how much they overlap. A screen input that holds two app assets and a max-amount flag and *projects* the Core request from them is not a twin, however many field names rhyme; a record that carries the same fields re-typed, so that both have to move together, is one whatever it is called. Holding the domain object *and* the row is the twin this rule exists to prevent: the model then has two places to answer the same question, and the two apps answer it differently.

```swift
extension GemNodeRow {
    var listItem: ListItemModel {
        latencyStatus.listItem(title: title.text(gemNodeLabel: Localized.Nodes.gemWalletNode), titleExtra: subtitle.text)
    }
}
```

`GemNodeRow` already carries the node, its title, its latest-block subtitle, its latency status and whether it can be deleted, so no model stands between it and the view: the scene reads `row.node.url` and `row.canDelete` and draws `row.listItem`. This is the same rule as [no hand-written twins](#6-where-derived-domain-answers-live), applied to the presentation layer. A composable that turns the row into platform values (Android's `ChainNodeItem`, which builds its list item from the row) is the [translation](#a-ui-state-class-translates-the-view-state-it-does-not-re-shape-it), not a twin: it holds no copy of the row.

A shared view reads the record through the same kind of extension:

```swift
extension GemValueHeader {
    public var valueHeader: ValueHeader {
        ValueHeader(assetImage: icon?.assetImage, title: title.text, subtitle: subtitle?.text.text, buttons: actions?.headerButtons ?? [])
    }
}
```

```kotlin
class TransactionDataAggregateImpl(
    private val row: GemTransactionRow,
) : TransactionDataAggregate {
    override val id: TransactionId = TransactionId(row.id)
    override val title: GemTransactionTitle = row.title
    override val valueTone: GemValueTone = row.valueTone
}
```

When a member cannot read through the row — a title, a symbol, an id for the image — that field belongs on the Core row, not on a second thing the model holds alongside it.

Four questions settle where a member goes, in order:

1. **Is it a decision?** Which label, which order, which style, whether a thing is shown — it goes in the Core row. Never recompute it from the domain object the row was built from.
2. **Is it a displayed number?** Approximate quantities use `GemFormattedNumber` and the existing `text()` renderer. Exact atomic amounts retain their typed value, decimals and display policy as specified above. Reuse the corresponding renderer; add a shared number shape only for a real missing display requirement.
3. **Is it which slot a value lands in?** Whether a row shows a label on the left and a price on the right, or a price and a percentage, is a decision. Core names the slots — `GemAssetItemRow`'s `subtitle`, `subtitle_extra` and `trailing`, each a `GemLocalizedText` with its tone — so neither app switches on the kind to lay the row out.
4. **Is it a platform value?** A `Color`, an `Image`, a Compose or SwiftUI value — these are the only things the apps decide, and they go on an extension in the module's mapper files, never inline in the row model. The view reads `text.tone.color`; it never switches on a Core enum itself.

A row model whose body is anything but `row.` lookups has taken back a decision Core had already made. If you are writing `switch row.kind` in an app, the row is missing a field.

```swift
// Gemstone+Style.swift
extension GemValueTone {
    public var color: Color { ... }
}

// Gemstone+Localized.swift
extension GemLocalizedText {
    public var text: String {
        switch self {
        case let .priceAlertLabel(label): label.text
        ...
        }
    }
}
```

```kotlin
fun GemLocalizedText.string(context: Context): String = when (this) {
    is GemLocalizedText.PriceAlertLabel -> context.getString(label.stringRes())
    ...
}
```

Those extensions live in the app's [two mapper files](#one-mapper-per-app-names-every-core-key-it-renders), never in one file per type. A number's text never belongs in either — it comes from `GemFormattedNumber.text()`, which both apps already have once.

### Keep the crossings few

A record crosses by copy. Count calls and copied payloads, and measure the Rust work behind them. The rules below avoid unnecessary crossings without introducing a caching framework.

**Feature views do not call Core directly.** A body or composable can run repeatedly, so the model owns derivation and the view consumes the prepared result — [derived once and passed down](#a-screen-derives-its-record-once-and-passes-it-down). Do not introduce `remember` around a feature-level Core call as a substitute for the model boundary.

**Batch list projections.** Pass a bounded page to `transaction_rows(transactions)` in one call. Batching saves repeated calls, but every transaction and resulting row still crosses the boundary. When most rows stay the same, measure rebuilding the page against sending only changed items. Keep reuse keyed by all inputs that affect the row.

**Reuse list rows until their source changes.** Use the existing observed-query/flow projection rather than rebuilding a page for every row render. A separate cache is warranted only when measured and keyed by all inputs; observation-owned values are often sufficient.

**Derive shared boundaries once, then label sections.** A day header is today, yesterday, or a date. The existing API constructs the boundaries once per list build and calls `label` once per section. Both `boundaries` and `label` are exported methods, so the label calls below still cross FFI; they are not free local comparisons. Keep this work per section, not per row:

```rust
#[uniffi::export]
impl GemDayBoundaries {
    pub fn label(&self, day: GemDay) -> GemDayLabel {
        match day {
            day if day == self.today => GemDayLabel::Today,
            day if day == self.yesterday => GemDayLabel::Yesterday,
            _ => GemDayLabel::Date,
        }
    }
}
```

```swift
let boundaries = GemDayBoundaries.current          // one crossing per list build
boundaries.label(day: date.gemDay).title           // nil for .date, which the formatter prints
```

```kotlin
private val boundaries = LocalDate.now().gemDay().boundaries()   // one crossing per list build

fun format(date: LocalDate, locale: Locale): String = when (boundaries.label(date.gemDay())) {
    GemDayLabel.TODAY -> todayLabel
    GemDayLabel.YESTERDAY -> yesterdayLabel
    GemDayLabel.DATE -> DateTimeFormatter.ofLocalizedDate(FormatStyle.LONG).withLocale(locale).format(date)
}
```

Core owns the calendar-day boundary calculation and label policy. Each section label call copies those small values; native grouping still uses the device timezone. If profiling identifies section-label crossings as significant, batch them in the existing projection rather than adding a cache or duplicating policy speculatively.

**Measure crossings on both platforms.** iOS uses the C bridge and Android uses JNI; their overhead differs, so batch bounded list projections and measure on Android as well as iOS. Native locale separators and timezone grouping remain platform formatting. The day-label policy above stays in Core; do not duplicate it merely because its implementation is short.

**Derive the view state; do not store it.** Android composes it declaratively — `combine(session, isUrlLoading, assetPrice) { session.viewState(...) }` — and iOS's equivalent is a computed property, because the inputs a screen does not own arrive from a database observation it cannot hook. Storing the result and updating it by hand goes stale the moment one of those inputs changes without a call site remembering. Derive on read, and keep the crossings down by deriving [once per render and passing it down](#a-screen-derives-its-record-once-and-passes-it-down):

```swift
var viewState: GemFiatViewState {
    session.viewState(assetPrice: priceUsdQuery.value, isUrlLoading: urlState.isLoading)
}
```

```kotlin
private val viewState = combine(session, isUrlLoading, assetPriceUsd) { session, isUrlLoading, priceUsd ->
    session.viewState(priceUsd, isUrlLoading)
}.stateIn(viewModelScope, SharingStarted.Eagerly, session.value.viewState(null, false))
```

**Screen state is a record.** A `Record` copies once and every read afterwards is free, where a `uniffi::Object` crosses by handle but charges a crossing for every property read. Use an `Object` only when the state is large and read rarely, or when it owns something Rust-side. Screen state derives `PartialEq` so a Rust test can assert it as one literal; the generated Swift and Kotlin records compare by value either way.

### Field types

- Big-integer atomic quantities are `GemBigInt` / `GemBigUint`, never `String`. `String` moves the parse to every call site, and each one invents its own failure behaviour. The bindings type them too (`core/gemstone/uniffi.toml`): Kotlin sees `java.math.BigInteger`, Swift sees `BigInt` / `BigUInt`, so an app never parses a Core value and never `.toString()`s one to hand it back. The only parses left on the apps are of generated models and database columns, which are strings by generation.
- Ids cross as their Core custom types (`core/gemstone/src/models/custom_types.rs`), never as a `String` parameter, for the same reason.
  iOS: `uniffi.toml` maps each id to its `Primitives` type and `typed_identifiers` in `remote_types.yml` passes it through the generated mappers and mocks, so Swift never parses an id Core produced.
  Android: receives the identifier string; its id types live in `:gemcore`, which depends on the `:gemstone` bindings module, so the bindings cannot name them.
  Expected: intentional until the Android id types sit below `:gemstone`.
- A count, a limit or an index is `usize`, which reaches both apps as `Int` through the `GemInt` custom type (`core/gemstone/src/models/custom_types.rs`, `uniffi.toml`), never `u32`. A `u32` arrives as `UInt32` in Swift and `UInt` in Kotlin, and every call site then converts to and from the `Int` its lists, queries and constants use. Digit counts are counts too: `GemPrecision`, display places and input digit limits are `usize`. Decimals, basis points and durations stay `u32`, and where a place count is derived from decimals it converts once, on that line.
- `amount` is for `f64`. `value` is for big integers. Do not mix them.
- Full domain words, per the shared [naming rule](../skills/engineering-principles.md#clean-code-principles).

## 4. The store trait is the app's only persistence obligation

Core declares what it needs; each app implements it over its own database. Nothing else about the app's storage crosses the boundary. Apps may also implement narrow foreign ports for OS-only capabilities such as secure storage, notifications and sockets.

```rust
// services/<feature>/store.rs
#[uniffi::export(rust, foreign)]
#[async_trait]
pub trait GemPerpetualStore: Send + Sync {
    async fn save_perpetuals(&self, data: Vec<PerpetualData>) -> Result<(), GemServiceError>;
    async fn get_positions(&self, wallet_id: WalletId, provider: PerpetualProvider) -> Result<Vec<PerpetualPosition>, GemServiceError>;
}
```

An adapter maps reads and writes and nothing more — **no rules or mapping implementation inline**. Calling a named mapper or standard boundary conversion is expected; non-trivial mapping lives in a mapper file beside the adapter (`StoreModels.kt`) or beside the row it reads (`DbNFT.kt`).

**Stores only write rows whose values differ.** A blanket write churns observers and hides real changes.

**The native store speaks primitives only.** `ios/Packages/Store` and `android/data/services/store` never reference Gemstone, and a Core store trait is implemented only in the adapter layer (`GemstoneServices`, `data/services/gemstone`). Core types stop at the adapter, which maps them to primitives or store-owned types (`AssetsQueryFilter`) and passes Core values such as `transactionsListLimit()` in as parameters.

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

Use one trait per persistence owner; closely related rows such as contacts and their addresses may share a trait. Preferences use named `const` keys and typed accessors on the existing owner; apps never duplicate raw keys. Existing keys such as `price_alerts_enabled` are valid. Preference reads are infallible; secure-store failures must propagate.

Store methods use `get_*` for reads, `is_*` for boolean reads, `set_*` for preferences, flags or sets, `save_*` for upserts, `add_*` for inserts that must not overwrite, `update_<items>(…, items, delete_ids)` for reconciliation, `delete_*` for removals and `clear*` for a whole scope.

### Store adapter example: price alerts

The iOS adapter lives under [`GemstoneServices/Sources/Stores/`](../ios/Packages/GemstoneServices/Sources/Stores/) and uses the generated `toPrimitives()` conversion:

```swift
public final class GemstonePriceAlertStore: GemPriceAlertStore, @unchecked Sendable {
    private let store: PriceAlertStore

    public init(store: PriceAlertStore) {
        self.store = store
    }

    public func updatePriceAlerts(alerts: [Gemstone.PriceAlert], deleteIds: [String]) async throws {
        try store.diffPriceAlerts(
            deleteIds: deleteIds,
            alerts: alerts.map { (id: PriceAlertFormatter.shared.alertId(alert: $0), alert: $0.toPrimitives()) },
        )
    }
}
```

The Android adapter lives under [`data/services/gemstone/.../stores`](../android/data/services/gemstone/src/main/kotlin/com/gemwallet/android/data/services/gemstone/stores/):

```kotlin
class GemstonePriceAlertStore(
    private val priceAlertsDao: PriceAlertsDao,
    private val priceAlertFormatter: PriceAlertFormatter,
) : GemPriceAlertStore {

    override suspend fun updatePriceAlerts(alerts: List<uniffi.gemstone.PriceAlert>, deleteIds: List<String>) {
        priceAlertsDao.update(alerts.map { it.toPrimitives().toRecord(priceAlertFormatter.alertId(it)) }, deleteIds)
    }
}
```

Both implement the same conflict, missing-row and changed-only write semantics. A platform difference in those semantics is a bug, not a rendering choice.

### Atomic changes, concurrent publication and query contracts

Core computes a complete domain change; one feature-store operation commits related fields and rows in a native transaction. Moving policy out of an adapter must preserve its existing atomicity. A conditional update carries its condition or expected state into the write, so another writer cannot invalidate a Core pre-read. Use focused store operations and the existing transaction runners, not a generic unit-of-work framework.

The existing hide/unpin adapters are the atomic-write example: [iOS balance updates](../ios/Packages/Store/Sources/Stores/BalanceStore.swift) and [Android asset configuration](../android/data/services/store/src/main/kotlin/com/gemwallet/android/data/services/store/database/AssetsDao.kt) update both fields together. Core sends one asset-configuration patch, so separate hide and unpin calls would weaken the contract. Address-name replacement stays conditional, and perpetual collateral clearing stays one transaction.

Atomicity of one batch does not order overlapping operations. The [balance publication contract](#publish-each-source-of-a-refresh-as-it-answers) is how stale responses and different balance-kind updates publish without overwriting newer data. Preserve explicit wallet/asset identity and independent requests; a global lock is not a default solution.

Observed queries stay native. Their product contract specifies wallet scope, inclusion, ordering, limits and missing rows; paired adapter/query fixtures verify those semantics. Do not solve query parity by copying an unbounded wallet across FFI and sorting it on every emission. `BalanceStoreTests` and `BalancesDaoTest` are those contract tests, through the real GRDB/Room adapters (MIG6).

### A long list observes a growing window

A list that can hold hundreds of rows observes its first page and grows as the user scrolls. [`GemListWindow`](../core/gemstone/src/models/list.rs) holds the limit and its maximum, and `on_end_reached(row_count)` adds `LIST_PAGE_SIZE` when the rows shown fill the limit, up to the maximum. When they do not, it returns the window unchanged: every stored row is already shown.

The app keeps observing one query with that limit, so a new transaction, a status change or a filter change arrives exactly as before, and stable row ids keep the scroll position while rows join the end. The trigger is a row within `LIST_PREFETCH_ROWS` of the end: iOS calls `TransactionsList(onEndReached:)` from that row's `onAppear`, Android `LoadOnListEnd(listState)`. iOS grows the query with `ObservableQuery.setLimit`, which reads the larger window off the main thread and keeps the rows shown until it arrives; every other request change still reads synchronously, so a screen that sets a request and reads the value at once keeps working.

Activity, the asset screen and the perpetual screen use it, with `GemListWindow.transactions` on both apps. The perpetual chart does not read the list's rows: [`GemCandleSession::markers_request`](../core/gemstone/src/services/perpetual/candles.rs) asks for the market's trades from the first loaded candle on (`TransactionsFilter.created_from`), and for none before candles load, so the markers never depend on how far the list has scrolled. iOS swaps that request with `ObservableQuery.setRequestInBackground`, so a new period's trades are read off the main thread too. Rows come from the database only. A later page from Gem's server would be written into the store and read by the same window, never shown from the response.

### Publish each source of a refresh as it answers

A refresh that asks several sources at once — [`GemBalanceService.update`](../core/gemstone/src/services/balance/mod.rs) asks every chain of a wallet concurrently, and on each chain the coin, staking, token and earn balances separately — writes each chain as soon as that chain has answered, so the fastest network shows first ([product/wallet.md](product/wallet.md)). The contract each app's observers rely on:

- **One write per chain, and it is atomic.** Both adapters write a chain's batch inside a single database transaction, so an observed query never sees a chain half updated.
- **A source that fails holds nothing back.** On a chain, the components that answered are written even when another failed; across chains, one chain's failure never delays another's write. The first failure in request order is returned after every chain has finished, so the caller can report it without discarding good data. `published_balances` owns the component split and is tested on its own.
- **A source that fails leaves its rows as they were.** There is no "unknown" state: the previous values stay and stay visible, so a total computed while one chain is offline is a total of older values for that chain, not a total missing it.
- **The wallet is named, not implied.** Every write is keyed by the `WalletId` the refresh was asked for, so a response that lands after the user switched wallets writes the wallet it belongs to and never the one on screen.
- **Only rows whose values differ are written.** The refresh reads the stored rows, folds its updates onto them by kind — a stake answer does not clear a coin's available balance — and drops the rows that come back equal.
- **Overlapping refreshes publish in order, one wallet at a time.** Each refresh takes a sequence number when its fetch starts and holds that wallet's publication lane for its read-fold-write, so a concurrent coin and stake answer cannot lose each other and a response that arrives after a newer one for the same asset and kind is dropped instead of written. Other wallets and the price socket lane stay concurrent.

A write per chain notifies the observers once per chain, and a total read between two writes mixes the new values of one chain with the older values of another for that moment; the owner chose that over holding every chain back for the slowest.

## 5. The app maps; it does not decide

### iOS

There is no app-side service wrapping a Core service. The view model holds its screen's Core service and calls it; each call is one line in, one mapping out.

```swift
func refresh() async {
    details = await service.refresh(details: details)
}
```

Core → app mappings live in `GemstonePrimitives` as extensions. A mapping onto a *feature-internal* type stays in the feature — `GemstonePrimitives` cannot import a feature module, and reaching for one is the signal that the mapping belongs in the feature.

### Android

Commands and point reads call the generated service interface directly. An observed read is a query in `data/services/store/queries/`, the counterpart of an iOS `Store/Queries` type with the same name: one Room query that returns primitives, injected into the view model, which feeds each emission to the Core projection. [`PriceAlertsQuery`](../android/data/services/store/src/main/kotlin/com/gemwallet/android/data/services/store/queries/PriceAlertsQuery.kt) is the example, paired with iOS [`PriceAlertsQuery`](../ios/Packages/Store/Sources/Queries/PriceAlertsQuery.swift):

```kotlin
class PriceAlertsQuery @Inject constructor(private val priceAlertsDao: PriceAlertsDao) {

    operator fun invoke(assetId: AssetId? = null): Flow<List<PriceAlertData>> =
        (assetId?.let { priceAlertsDao.getAlertsWithAsset(it.toIdentifier()) } ?: priceAlertsDao.getAlertsWithAsset())
            .map { rows -> rows.mapNotNull { it.toDTO() } }
}
```

A query selects and joins rows; it neither decides nor calls Core. A case — an interface in `gemcore` `application/<area>/cases/`, implemented in `data/coordinators/<area>/` and bound by Hilt — exists only for the ports and shared in-memory state listed below; a new observed read is a query.

What stays a case is a platform port or Android-only state held in memory, never a read or a forward. The ports are `PasswordStore`, `ShowSystemNotification`, `NotificationPermissionRequests`, `AuthRequester`, `PerpetualObserver`, `ObserveRefreshInterval`, `ObservablePreferences` (the Android side of iOS `ObservablePreferences`), `SecurityPreferences` (authentication and the lock interval, implemented by `AppLockPreferences` apart from `UserConfig`, so preference readers never touch secure storage) and the support typing state (`GetSupportTyping`, `ClearSupportTyping`). The Android-only state is the start-up update offer shared by the store prompt and the universal-APK banner (`SyncAppUpdate`, `ObserveAppUpdateOffer`, `SkipAppUpdate`); the push-enabled state shared by Settings, support, new wallets and `FCM`, and the push token (`GetPushEnabled`, `SwitchPushEnabled`, `EnablePushForSupport`, `EnablePushForNewWallet`, `SetPushToken`, `RequestPushToken`); the WalletConnect commands that drive `GemWalletConnectClient` over the relay socket, the counterpart of iOS `WalletConnectorService` (`PairWalletConnect`, `SyncWalletConnectSessions`, `DisconnectWalletConnection`, `ApproveWalletConnection`, `ApproveWalletConnectAuthentication`, `RespondWalletConnectRequest`); the transaction rows shared by the activity, asset and perpetual screens, warmed at start and cached per filter and limit (`GetTransactions`, reading `TransactionsQuery`); the sorted wallet rows kept from the first open of the wallet list (`GetAllWallets`, reading `WalletListItemsQuery`); the wallet's asset rows, list rows and home state kept from start for the stored first frame (`GetWalletAssets`, reading `AssetsQuery`, `GetActiveAssetsInfo`, and `GetWalletHomeState`, reading `AssetFiatValuesQuery`, `PerpetualWalletBalanceQuery`, `BannersQuery`, `NFTQuery` and the list rows); the session, current wallet and currency in one eagerly shared `StateFlow` (`GetSession`, `GetCurrentWalletId`, `GetCurrentCurrency`, `SetCurrentCurrency`); and `GetNftAssetDetails`, which composes `NFTAssetQuery` with `GemNftService.ensure_asset`. `SendSupportMessage` forwards to `GemSupportService` for a lifetime, not a rule: it runs the delivery in the app's scope, because a cancelled Kotlin coroutine drops the Core call it awaits and leaving the chat would strand the message as sending; Swift cannot cancel a Core call, so iOS needs no counterpart. `RespondWalletConnectRequest` and `ApproveWalletConnection` start their answer in `WalletConnectCoordinator`'s scope for the same lifetime: replacing a review screen must not drop an answer the user already gave, as iOS answers from `WalletConnectorService`. A feature module depends on neither `:data:services:gemstone` nor `:data:coordinators` and holds no store; `just check-boundaries` rejects both.

The store is the change trigger. Core is the decider. Core has no observation primitive, and that is the only reason the app watches its own tables.

### Navigation values are app types

A navigation stack matches a pushed value, or a route key, to its destination by exact type, and it does so silently: a push with no destination for its type does nothing, reports nothing, and still compiles. The push and the destination sit in different modules, so the route is a contract between two files that never see each other, and it has to be a type the app owns and changes deliberately. A generated transport record is not that type — its shape follows the FFI, so replacing one generated type with another under a screen breaks every link that pushed the old one while the build stays green. On both apps the matched type is the app's own — a `Primitives` value when the destination already takes one, otherwise an app input that carries the payload — and never the generated record itself. Map to it in the model rather than in the scene, and let the record stay the payload the screen reads once it is there. Exercising the link is the only thing that proves a route. The same line holds for which screen is showing: iOS pushes a `navigationDestination`, Android swaps an `AnimatedContent` over a page enum, and neither is a decision Core can hold without forcing one platform's idiom on the other. What crosses is what each page *needs* — the gates, the validity, the resolved value — not which one is on screen.

```swift
// iOS scene: the row pushes the app's validator, the selection maps Core's row
NavigationLink(value: validatorSelection.selectedValidator) {
    ValidatorView(row: validatorSelection.selected)
}

public extension SelectionState where T == GemValidatorRow {
    var selectedValidator: DelegationValidator {
        selected.validator.toPrimitives()
    }
}

// iOS stack: the destination takes the same app type
.navigationDestination(for: DelegationValidator.self) { validator in
    ValidatorSelectScene(model: viewModelFactory.validatorSelectScene(currentValidator: validator, ...))
}
```

```swift
// an app input carries a payload that has no Primitives equivalent
public struct ConfirmTransferInput: Hashable {
    public let data: GemTransferData
}
```

```kotlin
// Android: a route key is a serializable record of primitives
@Serializable
data class AssetRoute(val assetId: AssetId) : NavKey
```

Pushing `GemValidatorRow` and matching `.navigationDestination(for: GemValidatorRow.self)` compiles and works until one of the two changes; pushing it against the destination above compiles and does nothing.

### A view never names a Core type

The boundary is where a feature interprets domain data. Its model holds the Core record and exposes prepared platform values; declaring a domain twin is a [separate violation](#6-where-derived-domain-answers-live). Feature views must not call Core, select localized wording from domain cases or reconstruct domain decisions. Shared renderers deliberately accept Core row records, and exhaustive dispatch of an opaque row key to its existing renderer/model is allowed. A type name alone is not a reason to add a wrapper.

Two common leaks are a view switching on a Core enum to pick localized text, and a child feature view receiving a raw domain record that it interprets itself. Move that translation into the model; direct pass-through to a shared row renderer remains intentional.

```swift
// scene
CurrencyInputValidationView(text: $model.amount, error: model.amountError, config: model.currencyInputConfig)

// model: the Core enum stops here
var amountError: (any Error)? {
    let state = viewState
    return switch state.phase {
    case .noInput, .loading, .noQuotes, .failed: nil
    case .invalidInput: state.phase.inputErrorText.map(AnyError.init)
    case let .invalid(check): check.errorText(locale: locale).map(AnyError.init)
    case .ready: state.amountCheck.errorText(locale: locale).map(AnyError.init)
    }
}
```

```kotlin
// composable
error = uiState.amountError ?: ""

// ui/localization/GemstoneText.kt, called from the view model: the Core enum stops here
fun GemFiatViewState.amountErrorText(context: Context): String? = when (val phase = phase) {
    GemFiatQuotePhase.InvalidInput -> context.getString(R.string.errors_invalid_amount)
    is GemFiatQuotePhase.Invalid -> phase.check.string(context)
    GemFiatQuotePhase.Ready -> amountCheck.string(context)
    GemFiatQuotePhase.NoInput, is GemFiatQuotePhase.Loading, GemFiatQuotePhase.NoQuotes, is GemFiatQuotePhase.Failed -> null
}
```

Naming a Core type is not the test; deciding from one is. A view that iterates a row key and hands each case to a component is doing what [§ 3](#3-return-one-record-that-answers-the-whole-question) asks — the key is the screen's contract, and the switch over it is exhaustive on purpose. Some scene and `presents/` files name a Core type for exactly that reason.

The shapes that close a leak are a row model with an app kind or destination where a view would switch on a Core row key, a model the view model vends where a Core record would pass through to a child view, and a closure typed by the view model where a view would declare a Core-typed callback; navigation payloads are the app's inputs (`ConfirmTransferInput`, `AmountInput`).

What to grep for is a view that interprets a domain answer outside its mapper: a `switch`/`when` over a Core type whose arms produce `Localized.` or `stringResource` — the localized text belongs to the app's mapper, not the body — or a Core record passed into a child view's initializer. On Android:

```
rg -tkotlin -U 'when \([^)]*\)\s*\{[^}]*(stringResource|R\.string)' android/features --glob '**/presents/**'
```

and its Swift equivalent over `Sources/Scenes/` and `Sources/Views/`. The pattern also matches switches over app enums; a hit over a Core type is a decision that has to move one layer down, and everything else the type-name grep finds is the contract working.

### One mapper per app names every Core key it renders

Every Core value an app turns into a platform value goes into one of exactly two files per app, and a new `SomeGemType+Module.swift` or a feature-level mapper is always the wrong answer:

| | iOS | Android |
|---|---|---|
| Core key → localized text | `PrimitivesComponents/Sources/Extensions/Gemstone+Localized.swift` | `ui/src/main/kotlin/.../ui/localization/GemstoneText.kt` |
| Core enum → colour, image, or other platform value | `PrimitivesComponents/Sources/Extensions/Gemstone+Style.swift` | `ui/src/main/kotlin/.../ui/style/GemstoneStyle.kt` |

Every feature already imports `PrimitivesComponents` or depends on `:ui`, so a feature reads the shared mapping and never writes its own; the members are public. One file per app means one Core enum has one mapping per app: a feature that needs a second phrasing of the same key — a tab title and a field label — adds it to that file under a different name, the way Android's `tabStringRes` and `fieldStringRes` do. A view model, a scene or a composable that maps a key somewhere else has taken the app's vocabulary private, and the two apps drift one key at a time: the same title reads "Claim Rewards" on one app and "Rewards" on the other, or one field gets two labels. A service that turns a Core failure into an `Error` is not a presentation mapper and stays out of that file (`Error+GemstonePrimitives.swift`).

The mapper is the only place a `Localized.`/`R.string` is chosen from a Core variant, which is what makes the two apps comparable. `just check-mappers` reads the two localization files into variant → key, resolves both keys to their English text, fails on every variant the two apps resolve differently, and fails on any other `Gemstone+Localized.swift`, `Gemstone+Style.swift`, `GemstoneText.kt` or `GemstoneStyle.kt`. It only sees a variant while both mappers hold it, so a key mapped anywhere else is invisible to it. `just check-docs` does the same for the guidance: every link in `docs/`, `skills/` and the `AGENTS.md` files has to point at a file that exists, a heading that exists, and — when the label is a backticked name — a symbol that is still in that file.

The mapper check compares variants found in both mapper files; it does not prove coverage or domain parity. `just check-boundaries` is the structural gate (MIG5): a rule joins it when a regex can decide it exactly and stays a review lead when it cannot. Rules are declared in `scripts/check-boundaries.toml`; `scripts/check-boundaries.py` only checks each kind of rule, so a new rule is a config entry unless no kind fits, and a rule that lands before its last violation is fixed lists those files under `known` until they are. Treat a census hit as a review lead and explicitly exempt shared renderers, native ports, DI and legitimate child dependencies.

Chain and asset icons come from Core: `ChainConfig.icon_chain` supplies the chain logo; `GemAssetConfigService::asset_icon` chooses the asset image and badge. An EVM layer 2's native coin uses Ethereum's image only when it is ETH; the family alone does not decide its gas coin.

### A UI state class translates the view state; it does not re-shape it

Compose screens collect a single state object, and the temptation is to declare it as a mirror of the Core view state — the same fields, re-typed. That is a twin with a different name: every Core field it restates has to be maintained in step, and the Core types it carries reach the composable anyway, so the [view boundary](#a-view-never-names-a-core-type) is not actually closed.

A UI state class is the **translation** of the Core view state into platform values. It holds no Core type. Every property is a `String`, a `Boolean`, a `@StringRes` id, or an app enum, and each one names what the view does with it rather than what Core called it.

```kotlin
data class FiatUIState(
    val isLoading: Boolean = false,
    val amountError: String? = null,
    val quotesMessage: String? = null,
    @StringRes val actionTitle: Int = R.string.common_continue,
    val retries: Boolean = false,
    val buttonState: ButtonState = ButtonState.Disabled,
    val canSelectProvider: Boolean = false,
)
```

A state that carried `GemFiatQuotePhase`, `GemFiatAmountCheck` and `GemFiatButtonAction` straight through would make the composable branch on all three, and a new Core case would break a screen instead of a model.

Two consequences worth stating:

- **Localization happens in the view model layer,** because that is where the branch over the Core enum lives. An Android view model takes `@ApplicationContext` and hands it to the module's mapper (`FiatViewModel` calls `amountErrorText(context)`); a `@StringRes` id on the state is the alternative when no arguments are needed. iOS resolves `Localized.*` in the model or its mapper for the same reason.
- **The tests improve.** A test that asserts `uiState.phase == GemFiatQuotePhase.Failed` asserts a Core value the user never sees; asserting `uiState.quotesMessage` and `uiState.retries` checks what the screen actually shows.

The same rule reads on iOS as: the view model exposes `String`, `Bool` and app enums; the Core record stays private behind them. A row model is the small case of this — it holds the Core record and exposes platform values from it — and a UI state class is the screen-sized one.

### A list row renders from one shared row model

Both apps draw a plain list row from one component model: `ListItemModel` in iOS `Components` and `android/ui`. It carries the finished title, the title tag, the extra line under the title, the value on the right with its extra line, the leading image and the info sheet, each with a style the view resolves to a font and colour. A sectioned screen returns `ListSection<T>` — an id, an optional title and the items — and the scene renders it with one call: `ForEach` over the sections on iOS, `listSections` on Android.

The view model builds the model and the scene only renders it: `ListItemView(model: model.listItem(for: row))` and `ListItem(model = row.model, listPosition = position)`. A row that also acts carries the app action beside the model — `GetAssetOptionUIModel(action, model)` — and the scene reads the action, never the row key. An address row carries the prepared display/copy information and explorer link; the existing shared address renderer may use its dedicated adapter, but feature scenes do not call an address service or reconstruct shortening rules. A switch or a picker renders the same model with the control in the accessory slot; a dropdown picker keeps its options beside the model. Every model row draws its title in the regular body weight on both apps (iOS `.body`, Android `bodyLarge`) whether or not it carries an image or an extra line; a heavier title belongs to a rich composite, never to the shared renderer. Line limits match as well: the title is one line and the line under it wraps unless the row sets `titleLineLimit` or `titleExtraLineLimit`, the same fields on both apps. Moving a row onto the model starts from its iOS twin: a twin that is a `ListItemModel` moves onto the model, a twin that is a composite (the error and info notices, for example) keeps the matching composite on Android or moves to a shared `GemListRow` variant on both apps; before and after, compare the old view's text styles, line limits and slots with the renderer path it lands on, on a device. A trailing image — the wallet icon beside a confirm value — is an accessory, not the model's image (Android's `GemListRowView` draws it through `DataBadgeChevron`), so the model's `image` stays the leading slot on both apps.

Three kinds of row stay outside the model on purpose. The row primitives themselves (`PropertyItem`, `LinkItem`, `ListItem`) are what the model renders through. Rich rows with their own layout stay composites on both apps, named in pairs so a new screen reuses the pair instead of rebuilding it: asset — iOS `ListAssetItemView`, Android `AssetListItem`; recent assets — iOS `RecentsSceneViewModel.listItem`, Android `AssetListItem`; wallet — `WalletListItemView`, `WalletItem`; chain — `ChainView`, `ChainItem`; NFT — `GridPosterView`, `NftListItem`; transaction — `TransactionView`, `TransactionItem`; delegation — iOS `GemDelegationListRow.listItem`, Android `DelegationItem`; validator — `ValidatorView`, `ValidatorItem`; swap provider — the provider row of iOS `SwapDetailsView`, Android `SwapProviderListItemView`; network — iOS `ListItemImageView` with the chain image, Android `PropertyNetworkItem`; balance — iOS `AssetBalanceView`, Android `PropertyAssetBalanceItem`. None becomes a `ListItemModel` variant, because each carries what the plain model does not: a semibold title, a badge, a status tag or a two-line trailing value. The iOS recents and delegation rows reach that weight through the row primitive's explicit title style, which is the rich family's iOS form rather than a plain model row, so the regular-weight rule above does not apply to them. Developer screens keep inline rows on both apps. Vector icons never reach a view model: Android carries `ListItemImage.Symbol` and resolves it to `AppIcons` in the image view. The toast a view model emits is the same `ToastMessage(title, image)` on both apps. A toast whose screen closes (a Confirm result, a saved contact, a failed payment verification, a link from outside the app that cannot open) goes to the one app-wide `ToastPresenter`, iOS in `PrimitivesComponents` and Android in `:ui-models`, which the app root draws over every screen; a screen that stays open shows its own. What each toast says and where it shows is in [PRODUCT § Toasts](PRODUCT.md#toasts).

What this replaces is the row assembled in the body: `ListItemView(title:subtitle:imageStyle:)` with values read off the view model one by one, and `PropertyItem`/`LinkItem` calls with a title id, a value and an icon passed as separate arguments. Both restate the row's shape on every screen, and the two apps then drift a field at a time. Copy [`ContactsSceneViewModel.listItemModel(for:)`](../ios/Features/Contacts/Sources/ViewModels/ContactsSceneViewModel.swift) and [`ContactsViewModel.listItem`](../android/features/contacts/viewmodels/src/main/kotlin/com/gemwallet/android/features/contacts/viewmodels/ContactsViewModel.kt) for a row, [`PriceAlertsViewModel`](../android/features/price_alerts/viewmodels/src/main/kotlin/com/gemwallet/android/features/price_alerts/viewmodels/PriceAlertsViewModel.kt) for sections, and [`RecipientViewModel`](../android/features/transfer/viewmodels/src/main/kotlin/com/gemwallet/android/features/transfer/viewmodels/recipient/RecipientViewModel.kt) for sections whose rows format an address through Core.

The NFT list, fiat transaction row and curated asset list use title left, secondary value trailing and chevron last. iOS `ListItemModel.subtitle` names that trailing slot, not a second title line. The NFT verified badge belongs to the grid (`GemNftRow.is_verified`), not the list; details use the collection status already held.

A row that opens another screen ends with the chevron on both apps, rich rows included (asset, position, price alert, transaction): iOS gets it from `NavigationLink` or `NavigationCustomLink`, Android draws `DataBadgeChevron` after the trailing value. A display-only row and a toggle row have none. A select-asset list decides from the flow's `GemSelectRowAction`: `Navigate` and `Select` rows open something and carry the chevron, `Toggle` rows do not.

### Dispatch Core work that can block

The `flowOn` above is not decoration. A synchronous Core call such as `GemTransactionDetailsService.detailRows` can read store callbacks that block on Room, and UniFFI polls the Rust future on the calling thread — so without it the read lands on main, where Room throws before any work happens.

The coordinator dispatches; it does not leave that to its caller. Whether a Core method touches a store is Core's business and can change without the call site noticing.

A view model is the one caller that does not name the dispatcher itself. Its work belongs to `viewModelScope`, which delivers every emission back on main, so the dispatcher has to be something a test can replace: it arrives as an injected `@IoDispatcher` parameter. See [Code Style](../android/skills/code-style.md).

Cheap pure projections and synchronous in-memory/preference reads can stay on the calling thread; this is how the session and one-derivation-per-render examples work. Calls that can touch a database, network or blocking platform port take the appropriate dispatcher at the boundary. Do not infer that a call is non-blocking merely because its FFI signature is async.

```kotlin
// suspend: move the call
override suspend fun getCurrentWallet(): Wallet? = withContext(Dispatchers.IO) {
    walletSessionService.getCurrentWallet()?.toPrimitives()
}

// Flow: flowOn after the operator that calls Core
val data: StateFlow<GemTransactionDetailRows?> = combine(
    walletQuery(walletId).map { it?.type }.distinctUntilChanged(),
    transactionQuery(walletId, transactionId),
) { walletType, transaction ->
    walletType?.let { type -> transaction?.let { service.detailRows(it.toGem(), type.toGem()) } }
}
    .flowOn(ioDispatcher)
    .stateIn(viewModelScope, SharingStarted.Eagerly, null)
```

The Flow example is [`TransactionViewModel`](../android/features/transactions/viewmodels/src/main/kotlin/com/gemwallet/android/features/transactions/viewmodels/TransactionViewModel.kt): `WalletQuery` and `TransactionQuery` supply the wallet it was opened for and the stored transaction, the view model's one service projects it, and the injected `ioDispatcher` keeps both off main.

## 6. Where derived domain answers live

The app uses Core's types. It does not declare a parallel record or enum of the same shape — that is two definitions of one thing, and every crossing pays for a two-way mapper. The confirm flow carries Core's `GemTransferData` through navigation (`ConfirmTransferInput`) for this reason, not an app enum restating its cases.

Choose the home from ownership first, then decide how it crosses FFI:

| Question | Home | Example |
|---|---|---|
| A field the value already carries, but the generated shape lacks a common accessor | thin app mapping extension | `inputType.stakeType` (Android) |
| A pure answer has one honest domain receiver; additional value arguments are allowed | method on the receiver | `bannerKey.identifier()`, `input.addAddress(addresses)` |
| A pure rule has no honest receiver | private rule called by the owning service | `selectable_fee_assets(...)` |
| The answer requires I/O, stored dependencies or platform ports | method on the service that owns the flow | `confirmation.preload(revision)` |
| An app value must be encoded into a Core case | app mapping extension | `.stake(asset, stakeType)` |

**Never add a free exported function or a service wrapper — stateless or not — for an answer already owned by one local Core type.** The transfer record answers for itself: `GemTransferData` exports `input_asset()` and `title()`, and the apps call `transfer.inputAsset()` rather than asking a service or a free function. A method that ignores `self` is the same mistake even on a service with real dependencies: a simulation's asset ids are `SimulationResult.asset_ids()`, not a method on an eight-dependency orchestrator. Keep the owning service when the rule performs I/O, holds real dependencies, or combines inputs without a single honest receiver. A request record is an honest receiver when it contains the complete instruction: `GemContactAddressInput.add_address(addresses)` owns its replacement identifier and new address; `GemContactEditorService.add_address(addresses, input)` would ignore every service dependency.

Do not manufacture a receiver by choosing the first parameter. The type is honest only when the answer is part of that type's meaning, the method uses `self`, and extra arguments are plain input values rather than stores, clients or services. For a repository-owned Rust type, prefer an inherent `impl Type`; do not create a one-method extension trait to imitate Swift or Kotlin. Intrinsic structure belongs in the defining crate (`SimulationResult.asset_ids()`), while feature or product policy remains in Gemstone even when it consumes a primitives type.

### Ownership is not transport

A receiver method on a Gemstone-local UniFFI record or enum can cross FFI. Export it only when an app calls it. A generated model type defined in a repository-owned Core crate can own canonical inherent Rust behavior there, but `just generate-models` does not generate that method in Swift or Kotlin. A type merely declared through `#[uniffi::remote]` is defined elsewhere, so Gemstone cannot add an inherent receiver; use a private rule or adapter rather than inventing one. A thin app extension may expose a structural field projection when transport omits it, but it must not copy product policy.

When mobile needs behavior that cannot cross on its honest receiver, prefer folding the answer into an existing aggregate operation. If the UI genuinely needs a standalone pure projection, add it to an existing cohesive FFI adapter such as `PriceAlertFormatter`; do not put it on an I/O service whose dependencies it ignores and do not create a one-method object. `SimulationResult.asset_ids()` is the folded case: it lives in `primitives`, and the confirm and WalletConnect flows call it inside their own loads (`ensure_simulation_assets`), so no app needs it and no app copies it.

A rule that answers for one value lives on that value or is a projection of it, not a method on an object with nothing in it: `swap_quote_summary(quote, from_asset, to_asset)` carries the minimum receive and the rate of a quote, `GemSwapValue::price_impact(receive)` compares two priced amounts, `GemCustomFee::estimate` builds a custom fee and `transaction_rows(transactions)` builds rows. The apps and their tests construct the value; nothing has to be mocked to reach a rule. `GemSwapQuoteService` is the swap screen's real service — swap, balances, preferences, the price stream and the session behind one object — and none of those rules sits on it.

A stateless exported object is acceptable only as a cohesive FFI codec or formatter when UniFFI cannot express an honest receiver or the operation spans several transport types. Name that role explicitly, give it no I/O dependencies, and delegate intrinsic behavior or feature policy to the owning receiver or private rule where possible. `PriceAlertFormatter` is the current transport adapter. A one-call forwarding object is still a wrapper and should be removed.

`#[uniffi::export]` on an `impl` processes every function in that block regardless of Rust visibility. `pub(crate)` does not remove a method from generated bindings. Put only intended FFI methods in the exported block; move helpers to a separate unannotated `impl` and give them the narrowest Rust visibility. Derive `uniffi::Record`/`uniffi::Enum` only for types that actually cross FFI. After changing an exported member or type, regenerate bindings and build both apps — one platform may never have called the method the other still needs.

The generated code mapper crashing on an unknown `Chain` or `Currency` is not the same problem and is not wire handling: the app's enum is generated from the same Core enum in the same build, so the two cannot disagree at runtime, and a crash there reports a broken generation rather than a server value. The one path that can reach it is a downgrade reading a store a newer build wrote; that is not a supported install path, and widening the mapper would hide the generation bug it exists to catch.

Use tolerant entry decoding only where the payload contract permits independent entries to be skipped. The price/rate stream uses `deserialize_known_entries`, so one unknown currency does not discard all prices. This is not a blanket rule for transaction, wallet recovery or authorization payloads: required inputs must remain complete and fail closed under the [security contract](../skills/security.md).

A store read that both apps compose is a generated model once every atomic value stays typed. `AssetData` is the example: `primitives` declares it with its `Balance` fields marked `serialized_as = "BigIntValue"`, which generates a `BigUInt` on iOS and a `BigInteger` on Android, both store adapters fill it, and Core's asset rows and its amount, swap, stake and asset-details inputs take it as it is, so neither app keeps a twin or converts it into `GemAssetBalance`. A composite whose generated form would reach the apps as text to parse (a plain `BigUint` renders as `String`) stays app-side until the generator keeps it numeric.

A generated mapper names its direction on both apps: `toPrimitives()` reads a Core value into the app's type and `toGem()` sends one back. An untyped `map()` on both sides made a diff unreadable and let a reviewer miss a crossing going the wrong way. A mapper between two app types keeps `map()` — the directional names mark the FFI boundary and nothing else.

Encoding members are scaffolding, not a pattern to copy. `core/bin/generate/remote_types.yml` lists what `just generate-models` maps: `remote` types get `#[uniffi::remote]` and structural mappers on both apps; `codes` are string-backed enums that cross as their code and get `Primitives.X(core:)` / `.rawValue` on iOS and `toX()` / `toGem()` on Android; `identifiers` are hand-written parsers the record mappers call by convention (`X(core:)` / `.identifier` on iOS, the `X(identifier)` constructor / `toIdentifier()` on Android); `mocks` are the types it writes one test mock for on both apps: the generated model where primitives declares one, otherwise the UniFFI record or enum gemstone exports (`GeneratedMocks.swift` in `Primitives/TestKit` and `GemstonePrimitives/TestKit`, `GeneratedMocks.kt`; rules in the apps' testing guides). `records` names the store record each app keeps a model in; the generator reads the record declarations and writes `toRecord(keys)` and `to<Model>()` for both (`Store/Sources/Generated/RecordMappers.swift`, `generated/EntityMappers.kt` in the Android store), copying fields by name, with the spec's `keys` (a parent key the caller passes), `fields` (a renamed or flattened column), `flatten` (a nested model stored under a column prefix), `defaults` (a model value the record stores optional or not at all) and `write_only` (a record read back through a join). A record field outside those needs a default in its declaration, and a mapping with real logic stays hand-written beside its record: the `Asset` and `Transaction` id splits, `Balance` amounts derived from decimals, `Banner` and `AssetMarket` reassembly, `Price` and `Node` checks. Before adding a `remote` type, verify that the generator can represent its full shape and inspect both generated mappers. It handles fieldless enums and records whose fields are scalars, `DateTime<Utc>`, other remote types, codes or identifiers, plain or wrapped in `Option` / `Vec`, whatever subdirectory of `primitives/src` declares them; a `#[model(skip)]` field travels Core → app only and is filled with its empty value on the way back (scalars, `Option`, `Vec` and `String` have one; anything else fails generation). A data-carrying enum maps too when it keeps a twin, as long as each variant carries at most one unnamed payload — a twin renders a named or multi-field variant as a type of its own, which the generator will not invent. A type an app never looks inside does not need a model on either side: pass the wire text and let Core own the format. Never add a second app-side model or copy policy to avoid a gap in the generator; close the gap.

### Identifiers and structural records at the boundary

`Account`, `Wallet`, `SimulationResult`, `Delegation`, `StakeType` and `RedelegateData` already cross as structural remote records in `core/bin/generate/remote_types.yml`; use their generated mappers. `GemJsonValue` remains a JSON string custom type. Do not serialize a structural record just to cross FFI.

Rust signatures use domain types (`WalletId`, `AssetId`, `Chain`, `Currency`). The generated representation differs: `Currency` is a remote enum; `Chain` crosses as its string code; identifiers such as `AssetId`, `WalletId` and `TransactionId` cross as their stored strings. Map at the boundary with the generated conversions; do not replace typed Rust parameters with bare strings.

The identifier string matches native database storage. Mapping the binding directly to an app wrapper would also break Android's dependency direction: its primitives live in `:gemcore`, which depends on the standalone `:gemstone` artifact. Swift's ability to name `Primitives.WalletId` through UniFFI does not make that bridge symmetric. Revisit only if the module boundary changes.

## 7. At most one Core service; observed reads are queries

An iOS view model holds **at most one** Core service, named `service`, and it is **`private`**; a model that does not need Core holds none. Reuse the owning domain service when it already answers the screen. Add a screen-level service only when it genuinely composes collaborators or returns a cohesive screen result — never to satisfy a field-count rule. An Android view model holds the same Core service through its generated `GemFooServiceInterface` (`private val service`), plus the queries the screen observes (`PriceAlertsQuery`, `TransactionQuery`) and the session and preference observation ports (`GetSession`, `GetCurrentWalletId`, `GetCurrentCurrency`, `ObservablePreferences`), the Android side of what iOS observes through `ObservablePreferences` and the current wallet passed down from `RootSceneViewModel`. A case that only forwards a Core call — a setter over one service method, a lookup over another — is migration debt: delete it and call the service. A non-private service on iOS usually means the view is reaching through the model for a dependency. A second Core service added so a screen can answer one question is the same mistake from the other side: if the owning service can forward the call, it should, and a one-line forward on it is not a duplicate reader. `show_perpetuals` is the worked example: the preferences service keeps the rule, and the asset selection, perpetual and portfolio services each forward it to the screens they own, so no screen reads the preference itself. The observation seam still registers the setting — `ObservablePreferences.isPerpetualEnabled` on iOS, the `ObservablePreferences.isPerpetualEnabled()` port on Android — and the answer comes from the service.

**Native observation is intentional.** iOS holds `ObservableQuery<Query>` over GRDB `ValueObservation`, with `BindableQuery` as the database-injection seam. Android injects a query returning a Room `Flow`. Both are observation dependencies beside the service; neither is a second business owner.

**A value model may need no service.** `NetworkFeeSceneViewModel` renders `GemConfirmFeeSelection`, `GemFeeRateRows` and `GemFeeOptionItem` with callbacks. Injecting a service into a model that only reads those answers adds no behavior. Judge ownership by decisions, not member counts.

This limit does not count explicit platform ports such as a signer, keystore, observation source or navigation builder. Those remain narrow injected dependencies; they do not decide shared product behavior.

A store is not one of those ports. A store is the database side of a Core service, and a view model that holds one has reached past the service into what the service owns — the same coupling a second service would be, by a shorter path, and the operations it reaches for then exist on one platform only. The developer screen's clear actions are `GemDeveloperStore` operations its service exports, so both apps offer them from the one service each view model holds:

```swift
DeveloperSceneViewModel(walletId: walletId, service: developerService, devicePlatform: devicePlatform)
```

```kotlin
class DeveloperViewModel @Inject constructor(
    private val service: GemDeveloperServiceInterface,
    private val getSession: GetSession,
    val notificationsAvailable: NotificationsAvailable,
) : ViewModel()
```

A second service is never the way to reach a value the screen renders. When a view model needs an answer its own service does not hold, the fix is one of three, in order: the answer is a pure projection and becomes a function of the value it projects ([a row is projected from its value](#a-row-is-projected-from-its-value-never-fetched-from-a-service)); the screen's own service or session already receives the input and returns the answer alongside the rest of its view state; or the screen was drawn around the wrong service. Widening the constructor is not on the list, and neither is having the composition root call the other service and pass the result in — a factory line that reads `walletService.walletRow(...)` next to an unrelated service is the same coupling with a longer path.

When a real screen-level service is needed, name it for the screen it backs, not for the layer: `GemContactEditorService` backs the add-and-edit screen. No `Scene` or `Facade` in the name. A service that only forwards calls to an owner is wrapper debt, not the pattern: the contacts list screen holds the owning `GemContactService`. When a screen needs a cohesive answer from several Core owners, Core composes them:

```rust
#[derive(uniffi::Object)]
pub struct GemContactEditorService {
    contacts: Arc<GemContactService>,
    payments: Arc<GemPaymentService>,
}

#[uniffi::export]
impl GemContactEditorService {
    #[uniffi::constructor]
    pub fn new(contacts: Arc<GemContactService>, payments: Arc<GemPaymentService>) -> Self { ... }

    pub fn scanned_address(&self, input: String) -> GemContactScannedAddress { ... }
    pub async fn save_contact(&self, input: GemContactInput) -> Result<Contact, GemServiceError> { ... }
    pub fn new_session(&self, contact: Option<Contact>, addresses: Vec<ContactAddress>) -> GemContactSession { ... }
    pub fn new_address_session(&self, contact_id: String, existing: Option<ContactAddress>) -> GemContactAddressSession { ... }
}
```

The pure address-list transformation stays on its request value: `input.add_address(addresses)`. It does not belong on this service because it uses none of the service's dependencies.

A sheet belongs to the screen that presents it and shares that screen's service. A screen you navigate *to* is a different screen with its own.

### Direct service calls and observed reads

On iOS, the factory injects the generated protocol into the view model alongside native observation:

```swift
@Observable
@MainActor
public final class SupportChatSceneViewModel {
    private let service: any GemSupportServiceProtocol
    private let typing: ObservableSupportTyping

    public init(service: any GemSupportServiceProtocol, typing: ObservableSupportTyping) {
        self.service = service
        self.typing = typing
    }
}
```

`ViewModelFactory.supportChatScene()` supplies these dependencies; feature packages never read app-level environment service keys. A class implementing a Core store or platform trait is an adapter. A class that merely re-exposes Core calls is a redundant wrapper.

Android likewise calls the service directly for commands and point reads. [`PriceAlertsViewModel`](../android/features/price_alerts/viewmodels/src/main/kotlin/com/gemwallet/android/features/price_alerts/viewmodels/PriceAlertsViewModel.kt) rereads persisted state after the command, including on failure:

```kotlin
private val alertsEnabled = MutableStateFlow(service.isEnabled())

fun togglePriceAlerts(enable: Boolean) = viewModelScope.launch(ioDispatcher) {
    alertsEnabled.value = enable
    runCatchingCancellable { service.setEnabled(enable) }
        .onFailure { errorState.value = it.errorText().text(context) }
    alertsEnabled.update { service.isEnabled() }
}
```

[`PriceAlertsQuery`](../android/data/services/store/src/main/kotlin/com/gemwallet/android/data/services/store/queries/PriceAlertsQuery.kt) separately observes the stored alerts with their asset and price; it does not wrap commands. Core classifies each alert through `alert_kind` and `PriceAlertFormatter`; the query only selects and joins the stored rows.

For a real platform-only concern, iOS uses a feature service in `Features/<Feature>/Sources/Services/`, constructed by the app and injected. Android uses an interface in `gemcore` `application/<area>/cases/`, implemented in `data/coordinators/<area>/`; that is the only thing a case is for. Neither path bypasses a Core persistence owner. Recent activity commands belong to `GemRecentActivityService`; the native stores supply persistence and observation, which both apps read through `RecentActivityQuery`.

### Composition services are reached through the screen service

`GemExplorerService`, `GemDeeplinkService`, `GemSwapService`, `GemAssetConfigService`, `GemPriceService` are *composition* services: screen services hold them, and a screen reads their answers through its own service — the chart's contract link rides in `GemChartService::sections`, the confirm screen's sender link rides in the wallet row of `GemConfirmation::snapshot`, the asset screen's share link, token link and swap pair ride in its `GemAssetDetails` record (`share_url`, `token_link`, `swap_pair`), and the confirm sheet's acquire flow rides in its `GemInfoAction::Acquire`. A composition service's method is exported only while an app still calls it ([no trivial exports](#no-trivial-exports)). One route per answer, and it is the screen service's: an answer also reached through a Hilt-injected coordinator or a `CompositionLocal` is a second route, and two routes disagree somewhere (a slippage default, an acquire-flow title). A composition service therefore reaches the Compose tree only at the root: the navigation builder, the one caller that is not a screen, reads `LocalDeeplinkService` and `LocalNavigationService` once in `rememberWalletNavigationState` and hands them to `WalletNavigator` as parameters; no feature composable reads one.

On Android the Hilt module binds both the concrete class and the generated interface (`fun provideGemFooServiceInterface(service: GemFooService): GemFooServiceInterface = service`): Core constructors need the concrete type to compose, view models and coordinators take the interface.

### A service never hands out another service

A service method that returns another service (`service.contactEditor()`) is the same reach-through as `model.nameService`, one level down: the caller depends on something it was not given. Every service is constructed in the composition root and injected. Returning `Arc<GemFooService>` from an exported service is migration debt, not an exception to this rule.

A **shared component** — `AddressInputViewModel`, `SelectableListViewModel` — takes the Core service it needs by its own protocol: `AddressInputViewModel` and `NameRecordViewModel` take `any GemNameServiceProtocol` (`GemNameServiceInterface` on Android), and the parent view model receives that `nameService` as a plain constructor dependency beside its `service` and passes it down. The screen service does not forward name methods and the client does not declare a protocol intersection (`any GemFooServiceProtocol & AddressInputResolving`) or a builder closure to reach the component's dependency — both hide a second dependency inside the first. `SelectableListViewModel(networks:)` needs only the dependency-free `GemChainService` and reads `GemChainService.shared` itself ([the fieldless exception](#8-services-are-injected-never-constructed-at-a-call-site)).

### The parent vends the child model, the view never reaches in

```swift
// wrong — the view assembles the child from the parent's internals
ContactAddressEditorScene(
    model: ContactAddressEditorSceneViewModel(
        defaultChain: model.defaultChain,
        nameService: model.nameService,
        addressService: model.addressService,
        onComplete: model.onAddressComplete,
    ),
)

// right — the parent owns the wiring, the view asks for a model
ContactAddressEditorScene(model: model.addressModel(mode: mode))
```

Where the child is a different screen with its own service, the parent cannot build it — feature modules cannot see the composition root. The app passes the builder in:

```swift
public func contactsScene(mode: ContactsSceneViewModel.Mode = .list) -> ContactsSceneViewModel {
    ContactsSceneViewModel(service: contactService, contactEditor: contactEditorScene, mode: mode)
}
```

Android does not hit this at all for a child of the same screen: one Hilt view model owns both pages and the composable switches on the page it reports, so there is no child model for a view to assemble.

```kotlin
AnimatedContent(targetState = uiState.page) { page ->
    when (page) {
        ContactEditorPage.Form -> ContactEditorScene(state = uiState, onAction = ...)
        ContactEditorPage.Address -> uiState.addressInput?.let { input ->
            ContactAddressEditorScene(input = input, onAction = ...)
        }
    }
}
```

The same applies to state: a view switching on the model's `mode` forces `mode` to be non-private. Name the decision on the model instead — `var rowAction: RowAction` — and the view switches on the answer, not the input.

### Depend on the generated abstraction, not the concrete object

On iOS, UniFFI generates a protocol for every exported object. `GemContactServiceProtocol` exists; importing `class Gemstone.GemContactService` at a consumer means that consumer cannot be substituted without relying on UniFFI's fragile no-handle test path. On Android the same holds for the generated `GemFooServiceInterface`: bind it in the Hilt module (`): GemReceiveServiceInterface = GemReceiveService(...)`) and inject the interface.

- **iOS consumers** (view models, components, validators) take `any GemFooServiceProtocol`.
- **Android consumers** take the generated interface, or the observed-read case, used by their layer.
- **The composition root** (`ServicesFactory`, `ViewModelFactory`) holds the concrete type — a UniFFI constructor needs it, and the root is the one place allowed to construct. Its fields are grouped by what they are: Core services, platform services, stores.

## 8. Services are injected, never constructed at a call site

A `GemFooService()` in a field initialiser or at file scope is a second instance the graph does not know about, and it is where an app-side variant creeps back in. `just check-boundaries` rejects a new one: it reads which services Core declares with no fields, and holds every other one to the composition roots named below.

- **iOS** — an owner (a service with a store, a client, a stream, or anything the app needs from launch) is registered in `ServicesFactory`, exposed through an `@Entry` in `ios/Gem/Types/Environment.swift`, and passed into the view model. A screen service — one that only composes owners for a single screen (`GemAssetDetailsService`, `GemChartService`, `GemTransactionDetailsService`, `GemWalletHomeService`) — is built in the `ViewModelFactory.xxxScene(...)` that builds its view model, from the owners the factory already holds. It is never a field of `AppResolver.Services` and never an `@Entry`: that constructs it on every launch of an app that may never open the screen, and hands views a composition detail.
- **Android** — provided in a Hilt module, injected. A Compose scene reads one instance from a `CompositionLocal` provided at `MainActivity` (`LocalChainService`) only for the dependency-free config services; a screen's Core answers come from its view model's service, never from a `CompositionLocal` inside a feature composable (a share link or a confirm button's acquire flow built there is a reach-through). A non-`@Composable` helper takes an explicit parameter — a `CompositionLocal` cannot be read outside a composable. Hilt scope and the requesting graph determine lifetime; `@Provides` alone guarantees neither screen scope nor deferred startup. Stateless composition may be shared. Mutable per-screen state belongs to a screen-lifetime instance or operation object, such as `GemConfirmation`, rather than an app singleton. Feature composables do not read screen services from a `CompositionLocal`.
- **A value type or a namespace of statics** takes the service as a method parameter only when the answer genuinely requires that service's dependencies. A pure receiver-owned answer stays on the receiver according to § 6.

Dependency-free FFI transport adapters are the exception: `PriceAlertFormatter` may be constructed locally because it has no state to substitute. Do not extend that exception to a service, store, client or a type whose behavior can cross on its honest receiver.

A fieldless Core rule object is the second exception. `GemAssetConfigService` and `GemConnectionService` carry no state, no store and no client, so a module-level lazy instance is not a second instance of anything — there is nothing to substitute and nothing to keep in step. Keep them there only while they back top-level extensions on a primitive that neither a composable nor a constructor can reach (`Chain.asset()`, `AssetId.icon()`, `ConnectionStatus.refreshInterval(kind)`); a caller that already has a view model asks its service instead. The same holds for the iOS `.shared` accessors in `Config.swift`: a leaf value model a view builds from a value — a row, a formatted address, a search predicate — has no constructor the composition root controls, so it reads the fieldless object directly. `ImportWalletTypeSceneViewModel` is that shape: it reads `GemChainService.shared` itself, so its parent vends it with no argument. What is never acceptable is a flow parent reaching for one to hand to a child: the parent takes the child's vendor from the factory, the way `ViewModelFactory` hands `ContactsSceneViewModel` its `ContactEditorSceneViewModel` builder. The composable reading one still [may not call it from its body](#keep-the-crossings-few).

Prefer the [generated abstraction](#depend-on-the-generated-abstraction-not-the-concrete-object) wherever a test needs substitution: any unstubbed method on a mocked concrete UniFFI object can reach a native handle the mock does not have.

The keystore is the one dependency a composition root does not pass around. `GemKeystore` unlocks a wallet's secrets given a password, so an app that holds one can sign without the service that decides whether signing is allowed. Each platform's keystore layer — [`GemstoneServices`](../ios/Packages/GemstoneServices) on iOS, [`data:services:gemstone`](../android/data/services/gemstone) on Android — builds the four services that need it (`GemWalletService`, `GemConfirmTransferService`, `GemSignMessageService`, `GemAuthService`) and hands out those, never the keystore. On iOS they come from [`LocalKeystore+Services.swift`](../ios/Packages/GemstoneServices/Sources/Keystore/LocalKeystore+Services.swift) and `gemKeystore` is `package`, so `ios/Gem` cannot name it; on Android they come from [`KeystoreModule`](../android/data/services/gemstone/src/main/kotlin/com/gemwallet/android/data/services/gemstone/di/KeystoreModule.kt), the only module that injects the Hilt binding. `just check-boundaries` rejects a `GemKeystore` outside those two layers.

### Construction example: price alerts

The shared owner is constructed in [`ServicesFactory.swift`](../ios/Gem/Services/ServicesFactory.swift) and passed through [`ViewModelFactory.swift`](../ios/Gem/Services/ViewModelFactory.swift):

```swift
let gemstonePriceAlertStore = GemstonePriceAlertStore(store: stores.priceAlertStore)
let priceAlertService = Gemstone.GemPriceAlertService(
    api: deviceApiClient,
    preferences: preferencesService,
    store: gemstonePriceAlertStore,
    device: deviceService,
    permissions: notificationPermissions,
)
```

Android's [`PriceAlertsModule`](../android/data/services/gemstone/src/main/kotlin/com/gemwallet/android/data/services/gemstone/di/PriceAlertsModule.kt) binds the adapters, concrete service for Core composition and interface for app consumers:

```kotlin
@Singleton @Provides
fun provideGemstonePriceAlertStore(priceAlertsDao: PriceAlertsDao, priceAlertFormatter: PriceAlertFormatter): GemstonePriceAlertStore =
    GemstonePriceAlertStore(priceAlertsDao, priceAlertFormatter)

@Singleton @Provides
fun provideGemPriceAlertStore(store: GemstonePriceAlertStore): GemPriceAlertStore = store

@Singleton @Provides
fun provideGemPriceAlertService(
    apiClient: GemDeviceApiClient,
    preferencesService: GemPreferencesService,
    store: GemPriceAlertStore,
    deviceService: GemDeviceService,
    notificationPermissions: GemNotificationPermissions,
): GemPriceAlertService = GemPriceAlertService(
    api = apiClient,
    preferences = preferencesService,
    store = store,
    device = deviceService,
    permissions = notificationPermissions,
)

@Provides
fun provideGemPriceAlertServiceInterface(service: GemPriceAlertService): GemPriceAlertServiceInterface = service
```

## 9. Errors

Use the shared [`GemServiceError`](../core/gemstone/src/services/error.rs) for ordinary API, store and service failures. Propagate required failures as typed errors or through the existing step-failure mechanism; only an explicit subsystem policy permits a fallback. Add a feature error enum in `error.rs` only when the app needs structured domain data to render or branch without parsing a message:

```rust
pub enum GemConfirmError {
    ScanMemoRequired { symbol: String },
    BalanceMissing { asset_id: AssetId },
    Sign { error: SignerError, chain: Chain, msg: String },
    ...
}
```

When a lower-level error has a canonical feature-level mapping, implement `From` once in `error.rs` and use `?`:

```rust
impl From<GemServiceError> for GemConfirmError {
    fn from(error: GemServiceError) -> Self {
        match error {
            GemServiceError::Cancelled => Self::Cancelled,
            GemServiceError::Offline => Self::Offline,
            error => Self::Load { msg: error.to_string() },
        }
    }
}
```

Use `map_err` only when the call site adds context or deliberately selects a non-default category, such as `Record`, or when a named mapper preserves structured `Offline`/`Network` gateway cases.

The app **localizes Core's error directly** — it does not translate it into a parallel app-side enum first. A duplicate taxonomy costs a mapping function, re-derives data Core already carries, and drifts. Classify Core's error where a screen needs to branch; do not re-wrap it.

### A command names its commit and recovery behavior

State what has been saved when a later step fails, whether the action can be retried, and how reconciliation repairs partial progress. Preserve intentional local-first behavior. A matching preference or unchanged row must not skip an unfinished required effect. Return existing structured outcomes/step failures where available; keep successful work and expose required failures consistently.

Wallet price requests use USD. `GemPriceService` applies the selected fiat rate once and preserves the USD price for later conversion; never pass server-converted prices into that path.

[Price updates](../core/gemstone/src/services/price/mod.rs) commit a stream tick with one `GemPriceStore.save_rates_and_prices(currency, rates, conversion, prices)` transaction: Core selects the optional current-currency conversion and converts the tick's prices at that rate, and each adapter commits the changed rates, the repricing and the prices together, so screens observe one change per tick. A failed write rolls the whole tick back so an identical-rate retry still applies. [Price-alert commands](../core/gemstone/src/services/price_alert/mod.rs) write locally first: an API refusal rolls the added or deleted row back. Turning alerts on, by the switch or by adding an alert, asks for notification permission every time, even when the preference is already on, and writes through `GemDeviceService::set_price_alerts_enabled`, which syncs the device at once; a sync that fails leaves the preference for the next device sync to send, so there is nothing to retry. Add a durable queue only if a later recovery requirement needs it.

Cancellation after an irreversible effect does not prove that the effect did not happen. Security exceptions, including scanner fail-open, remain explicit subsystem policy rather than incidental error handling.

`GemAmountError::display` also decides whether an error is shown: zero amount is silent on both apps, and an asset is named `Name (SYMBOL)` unless its name already equals its symbol.

### An error crosses to the app as a display, not as itself

Cases an error enum distinguishes for control flow are rarely the cases a screen distinguishes for presentation. When the two differ, give the error a `display()` returning a presentation enum, and let every app switch on that:

```rust
#[uniffi::export]
impl GemConfirmError {
    pub fn display(&self) -> GemConfirmErrorDisplay {
        match self {
            Self::SenderMismatch { .. } => GemConfirmErrorDisplay::Unknown,
            Self::InsufficientNetworkFee { asset, requirement } => described(network_fee_description(asset, requirement.as_ref(), no_fiat)),
            ...
        }
    }
}
```

The collapse is the point. Variants that read the same to a user merge into one display case; a nested error, an optional payload or a `from`/`signer` pair the screen never shows stops reaching the app at all. Without it each app re-derives the same branch, and the two drift on the case nobody checked. Answer per-variant questions the apps would otherwise each answer — whether a case has a detail sheet, say — in Core, so the app reads the decision rather than repeating the list. A case whose sentence its detail sheet also prints carries that sheet's `GemInfoDescription`, built by the same Core function with the sheet's extra fiat left out, so each app maps the sentence once.

## 10. Tests

| Layer | What it tests | Where |
|---|---|---|
| Core | the pure rule or intrinsic receiver behavior | owning module, usually `rules.rs`; beside the type for intrinsic behavior |
| iOS | the mapping Core → app types | feature tests, substituting an I/O screen service when needed |
| Android | the wiring — that the case passes Core's answer through | module unit tests, substituting the case or service interface |

Test each domain rule at its Core owner. App tests verify mapping, wiring, navigation and real adapter contracts; meaningful integration coverage is not redundant simply because it crosses Core. Delete an app test when it only restates the same rule through a mock, not merely because a Core change could make it fail.

A Core test double for a store or a port lives in the owning folder's `testkit.rs` (`#[cfg(test)] pub(crate) mod testkit;`), named after the trait it implements — `MemoryPreferencesStore`, `MemoryWalletStore`, `MemoryConnectionStore`, `TestWalletConnectSigner` — so a service test composes the doubles of every folder it depends on instead of writing one struct that implements six traits. Cross-cutting doubles (`TestAlienProvider`) live in `gemstone/src/testkit.rs`. A double that exists to probe one behavior of one test (a store that counts writes or delays a read) stays inline with that test.

**A test never hand-rolls a double a testkit already ships.** A `struct` in a test module that implements `Client`, `Target` or a store trait is a stand-in nobody else uses: it drifts the moment the real trait grows a method, and it asserts the stand-in rather than the path the app takes. Take the double from the owning crate's `testkit` — compiled into every debug build, never behind a feature and never copied — and drive the real request through it:

```rust
let client = AlgorandClient::new(MockClient::new().with_post_with_headers(|path, body, headers| {
    assert_eq!(path, "/v2/transactions");
    assert_eq!(body, [0xde, 0xad, 0xbe, 0xef]);
    assert_eq!(headers.get(CONTENT_TYPE).map(String::as_str), Some(ContentType::ApplicationXBinary.as_str()));
    Ok(br#"{"txId":"TXID"}"#.to_vec())
}));
```

`MockClient` encodes the body exactly as `ReqwestClient` and `RpcClient` do, so a handler that asserts bytes and headers is asserting the wire. References: [`gem_client::testkit`](../core/crates/gem_client/src/testkit.rs) and `mock_jsonrpc_client` for HTTP, [`gem_hypercore/src/testkit.rs`](../core/crates/gem_hypercore/src/testkit.rs) for a chain client, [`primitives/src/testkit/asset_mock.rs`](../core/crates/primitives/src/testkit/asset_mock.rs) and [`storage/src/testkit/scan_address_mock.rs`](../core/crates/storage/src/testkit/scan_address_mock.rs) for fixtures; call sites in [`gem_algorand/src/rpc/client.rs`](../core/crates/gem_algorand/src/rpc/client.rs) and [`gem_stellar/src/rpc/client.rs`](../core/crates/gem_stellar/src/rpc/client.rs).

**Reusable mocks live beside their types.** Values and reusable doubles come from the testkit that owns the type — `Type::mock()` in Core, `static func mock` in the iOS `TestKit`, `mockType()` in Android `testFixtures` — rather than a duplicate helper in each test file. Literal inputs, one-off overrides and behavior probes stay in the test; reusable missing shapes extend the existing mock. Placement and naming per platform: [Core tests](../core/skills/tests.md#testkit-mocks), [iOS testing](../ios/skills/testing.md#mocks), [Android testing](../android/skills/testing.md#shared-testkit).

### Do not test the same rule twice through a thicker stack

An app test that stands up a real Core service over a real store and then asserts *Core's decision* is a second copy of a Core test, paid for in database setup and simulator time. It fails for the same reasons the Core test does, and it goes stale in a different file.

What is worth an app test at that seam is the **store adapter** — that `GemstoneFooStore` maps Core's trait onto the app's table, with the right columns and the right round-trip. Assert what was written and read back, not which value Core chose to write.

```swift
// double layer — Core's rules.rs already asserts created-vs-imported
try await service.setupWallet(wallet: created.json())
#expect(try store.getBanner(id: "\(created.id.id)_onboarding")?.state == .active)

// worth keeping — the adapter and schema, which Core cannot reach
try store.addBanners([NewBanner(id: id, walletId: walletId, assetId: assetId, event: .stake, state: .active)])
#expect(try store.getBanner(id: id)?.state == .active)
```

```kotlin
// worth keeping — the stored asset joined back onto each row, which Core cannot reach
database.bannersDao().addBanners(listOf(warning.copy(id = "other-wallet", walletId = "wallet-2")))
val banners = BannersQuery(database.bannersDao())().first()

assertEquals(listOf(asset, asset), banners.map { it.asset })
```

- **Never mock a dependency-free constructible service** (`GemChainService`, `GemAssetConfigService`, …). Construct the real one. An app test may substitute an I/O screen service to test mapping or state; the returned Core answer is then a stated premise, not a rule assertion.
- **Never fabricate I/O to reach a rule.** An offline provider, in-memory stores and empty rows stood up so a test can touch rules that use none of them is always the wrong answer. Pass the answer in from the caller, or mock the service and state the premise.

A mock's defaults should be the *usual* case. A mock that fails by default becomes a trap the moment another method starts depending on it.

For consistency changes, deterministically delay or fail the relevant step and assert request applicability, ordering, partial progress and retry. Paired native tests must exercise actual GRDB/Room transactions for rollback, conditional conflicts, wallet scoping and observer-visible batches; a fake DAO cannot prove atomicity. Reuse the existing testkits and equivalent fixtures (MIG6).

## 11. Landing a change

Follow [Task Workflow](../skills/task-workflow.md) and the [Quality Checks closing matrix](../skills/quality-checks.md#closing-matrix). Implement shared behavior in Core, regenerate when its mobile contract changes, then wire both apps. Internal Core changes do not require regeneration.

A migration is complete when the replaced app logic, forwarding wrappers and obsolete exports are removed, meaningful tests follow their owners, and the applicable checks pass. Search both apps, extensions, nested fields and tests before deleting an export. Delete completed items from [TODO.md](TODO.md) in the implementing commit; commit or publish only when authorized.

### When the platforms disagree

Check the documented contract, callers, and tests: a difference may be intentional, or a test may pin a bug. Explain the evidence for the shared behavior before changing it. Ask only when the product decision remains unresolved; a passing test alone does not choose the contract.

## 12. A client's requests are one enum; the client only sends

**REST clients own a request target; JSON-RPC clients own a request enum.** Keep paths and request-specific metadata in the target. Credentials, transport, envelope handling, and pagination belong in the client. The deliberate exceptions are listed below.

The enum is a § 1 rule for a request: inputs in, wire format out, no transport, no secret, no clock. The two references are [`TronGridTarget`](../core/crates/gem_tron/src/rpc/trongrid/target.rs) for REST (`FooTarget` in `rpc/target.rs`) and [`SolanaRpc`](../core/crates/gem_solana/src/jsonrpc.rs) for JSON-RPC (`FooRpc` in `jsonrpc.rs`, method constants in `method.rs`). For a direct GET/POST without shared client work, use [`AptosClient`](../core/crates/gem_aptos/src/rpc/client.rs); do not add a forwarding `send` helper.

Inspect the [target](../core/crates/gem_tron/src/rpc/trongrid/target.rs) and [client](../core/crates/gem_tron/src/rpc/trongrid/client.rs) together; keep examples linked to their implementation instead of maintaining a second code sample here.

Variant fields are named: `GetAccount(String)` does not say what the string is. No path or query string is a `const`; `path()` builds every one. The target implements `gem_client::Target` (`path()`, `headers()` when a request carries one, and `content_type()` when a body is not JSON); the client owns the transport, the credentials, the clock, the signature, the envelope and the pagination loop. A method is `self.client.get(target).await` or `self.client.post(target, &body).await`. For `gem_client::Target`, do not add a body enum or a second dispatch over GET/POST variants to unify these calls; the device client's `gem_jsonrpc::Target` has a separate contract below. A private helper exists only for shared work: credentials (`TronGridClient::send`), a 404 that is a value (`StellarClient::get_or_not_found`), an envelope (`SnsClient::get_result`). A GET-only host needs only `path()`; `GemDeviceApiTarget` is the full shape with `method()`, `body()` and a signed header.

| Case | Shape | Reference |
|---|---|---|
| Path parameter | `format!` in `path()`. A chain or network segment is a field the target reads; a chain-to-slug map is a pure `fn` with its own test | `TronGridTarget`, Blockscout `/{chain_id}/…`, `alchemy_url` |
| Query string | Part of `path()`; a transport only ever sees a path. One or two fixed parameters are a `format!`; more, or any optional one, is a flat `Serialize` struct rendered by `build_path_with_query` (`None` omitted, values encoded, a slice of pairs for a repeated key). A client without a target yet calls `client.get(path).query(&query)`, which renders the same way | `GemApiTarget`, `CoinMarketsQuery`, Mayan `QuoteQuery` |
| Optional parameter | An `Option` field of the query struct, omitted when `None`, never a second variant | `TransactionsQuery { limit, fingerprint: Option<String> }`, `PaymentsQuery { cursor, .. }` |
| Method and body | The method calls `post(target, &body)` with the body it has; a POST variant carries nothing the path does not need. `Client` speaks GET and POST; the device client builds `gem_jsonrpc::Target` with a `method()` for PUT and DELETE. A host that multiplexes on the body (HyperCore `/info`, Cardano GraphQL) has a constant path and a variant per query | `AptosClient::submit_transaction`, `GemDeviceApiTarget` |
| Raw body | `String` for `text/plain` and form-urlencoded, `Vec<u8>` for binary; the content type from the target's `content_type()`, always a `ContentType` variant, never a `Content-Type` string in `headers()`. A body-carrying request declares `application/json` by default, so only a non-JSON body overrides it | Bitcoin `sendtx`, Stellar, Algorand, Aptos BCS, `SendSupportImage` |
| Credentials | `fn headers(&self)` on the client, empty when the key is blank (`Option<String>` decided once at construction), passed as `.headers(self.headers())`; a key the host wants in the query is appended by `send` the same way. Transport default headers are backend-only: `RpcClient` has none | `JupiterClient`, `NearIntentsClient`, Blockscout `apikey` |
| Request header | On the target: API version, idempotency key | TON emulate |
| Signature | A pure `fn` in `auth.rs` over method, path, body, timestamp and nonce; the client reads the clock and merges the result last. A refreshed token sits behind an injected port | `okx::auth::sign`, `GoPlusProvider::sign`, `build_device_auth_header` |
| Envelope | Unwrapped once in a private helper; a typed error body through `get_or_error::<_, ErrorResponse>`; a 404 that means "none" is a value (§ 3) | SNS `Response`, GoPlus `Response`, Mayan and THORChain `get_or_error`, Stellar `AccountResult` |
| Pagination | The cursor on the variant, the page size a `const`, the loop in the client with a page cap and a repeated-cursor guard; the loop takes a closure that builds the page's variant | `get_transaction_pages`, `AlchemyClient::get_nfts_by_owner` |
| JSON-RPC | `ToJsonRpcRequest` with constants from `method.rs` and typed parameter enums beside it; `requests` then `take_all`; the same enum posted to a path when a REST host has an RPC route | `SolanaRpc`, `EthereumRpc`, Chainflip broker |
| Construction | `new(client, key)` with `C: Client` already pointed at the host. Never `ReqwestClient::request` from a client: it bypasses `Client` and never works on the apps | `TronGridClient` |

**Tests.** A client test over `MockClient` or `mock_jsonrpc_client` asserts behaviour the wire shape does not show: an envelope's failure branch, the paths a pagination loop produced, the body and content type of a broadcast, a merged credential header. Do not test `path()` by copying its implementation into the expectation. A wire-contract regression test uses an independently specified request and exercises the real client through its mock transport.

**Redirects.** Backend clients are built from `gem_reqwest::builder()`, which follows no redirects, so a provider key never travels to another host. A client opts in at its own construction only when its upstream is known to redirect.

**Deliberate exceptions.** Two things stay on raw `reqwest` because they are not REST clients: the off-chain NFT metadata fetch (an arbitrary HTTPS URL read under a byte cap) and the egress node health probe (only the status matters). The OKX client sends the string it signed rather than a target, and `gem_reqwest`'s `NativeProvider` is the transport itself.

## 13. Shapes that were tried and reverted

These decisions explain the contracts above; they are not a migration checklist. Follow current subsystem and security contracts when an example here differs. Repo-wide build and tooling choices are in [§ 14](#14-repo-wide-choices-that-are-not-obvious-from-the-code).

### Ownership before wrappers

Forwarding-only services previously added dependencies without owning behavior. Use the [ownership matrix](#6-where-derived-domain-answers-live); a member-count rule does not justify a new service.

Shared child views cannot depend on whichever generated Core service their parent happens to hold. Making generated protocols inherit an app protocol or hiding the service in closures does not solve ownership. The parent computes the answer and passes values to the child. A dependency-free child is the intended result.

When services form a cycle, separate the responsibilities that caused it. Node runtime latency state, user node preferences and chain configuration are three owners; one service holding all three creates both a cycle and app-side fallback logic. Passing one service through another or exposing its internal store preserves the cycle.

### Return decisions and carry whole values

Returning ingredients made the apps independently derive transaction headers, stake actions and reward totals. [Screen records](#3-return-one-record-that-answers-the-whole-question) return those decisions together.

Pass a domain record when it already owns the needed fields. Breaking a delegation into chain, provider, state, and rewards makes app callers supply inconsistent constants, and a subset balance record adds a mapper on both apps for each new rule. Reuse the canonical record without exposing unrelated mutable dependencies.

Input parsing must preserve the source's meaning: human input and machine strings need different parsers. Returning a coarse success flag or rounding before checking precision discards information the next layer needs. See [number parsing](#number-parsing-human-input-vs-machine-strings).

### Presentation choices are decisions

Independent row composition drifted in titles, units, badges and selected values. The [row contract](#a-list-row-is-a-record-of-choices) and [number contract](#a-number-crosses-as-a-value-and-a-style-never-as-a-string-or-a-callback) keep those choices in Core.

A default argument that supplies an app's own answer hides that answer from review. Make the parameter required so every call site names where its answer comes from; the compiler then lists the places that were deciding on their own.

Count the copies before adding one. A rule that looks like two app-side duplicates is often three, with the third inside a Core crate that must agree with the other two. Search the workspace before introducing a shared answer, and make the existing owner the one that answers.

### State and lifecycle have an owner

Shared mutable screen state caused lifetime conflicts. Follow the [construction contract](#8-services-are-injected-never-constructed-at-a-call-site); a retained confirmation belongs to its operation.

Moving a store behind Core must preserve observable write order and failure behavior. Price alerts write locally before pushing to the API; reversing those steps delays the UI and loses the local update on a network failure. A refactor must preserve that behavior unless the task deliberately changes it.

Wallet creation, import, rename, deletion and switching have lifecycle effects beyond a database write. The owning Core workflow defines required setup and activation order, while native observers trigger lifecycle work. Do not split required setup between independent observers or declare an import successful before its required work completes. `GemWalletService::import_wallet` defines that order once (C53).

Operations on the current wallet read the Core session through their owning service. A nullable wallet passed through every app call site causes silent early returns and inconsistent account selection. Preserve explicit wallet identifiers for operations that intentionally target a different wallet; do not turn every operation into an implicit current-session operation.

### Async execution and SDK boundaries

Core futures progress while awaited; Gemstone has no async runtime of its own. Confirmation broadcasts, stores the pending transaction and returns its hashes. The `GemTransactionStatusService` foreign port schedules `GemTransactionStateService::track` off-thread; awaiting that poll would keep confirmation spinning until finality. Core decides what to track; the app supplies a lifetime and executor. Do not assume creating a future starts background work.

The app translates SDK events and forwards them; Core owns shared authorization, chain/account selection, routing, and replies, because two apps that each reimplement those decisions drift. Platform ports remain appropriate for secure storage, authentication, observation, and navigation under the current security contract; removing a dependency must not remove an auth gate. Signing is not a port: `GemConfirmTransferService` reads the keystore password once per submit and signs every message and transaction of that submit itself, so a flow that needs a second signature (a swap's Permit2 permit) adds it under the same read instead of a second prompt.

### Transfers and signed conventions

Apps carry Core-built transfer and action records instead of reconstructing them between screens; reconstruction grows app-specific switches for accounts, recipient fields, direction, max flags, and amounts. Core owns the conversion from a domain action to confirm data; navigation preserves that result.

A swap's confirm data is owned by the confirm screen, not carried as final. The Swap tap builds it once without any signature, only so a complete `GemTransferData` crosses. That data counts as quoted when Confirm opened; once Confirm asks the provider itself, it keeps the answer and its time as a `ConfirmSwapQuote`. `GemConfirmation::load` asks the chosen provider again through `GemSwapService::requote` when the quote is older than `SwapProviderMode::quote_lifetime` (one minute on-chain, five minutes across chains, because a cross-chain build allocates a deposit) or, once, when the data reports a pending Permit2 permit and no quote is held to rebuild with. The existing refresh timer and Retry therefore refresh the quote, while a fee change right after opening asks nothing. A re-quote sends the transfer's value as it is: the fee reserve a max swap keeps back was applied by the first quote and lives in that value. `submit` signs the data the load produced, because a deposit-address provider allocates a new destination on every build and the load is what the scan and the fee saw; only a pending permit makes it sign the permit and rebuild from the held quote through `GemSwapService::transfer_with_permit`. A pending permit rides in `SwapQuoteData::permit2`, and the EVM load takes the provider's gas limit for it, as it does for a pending approval, because unsigned calldata cannot be estimated.

A max swap of a native coin has one answer per provider, `Swapper::amount_mode`, and it must match the data the provider builds: `Flexible` for a deposit any amount can fill (`TransferAmountInput::calculate` takes the fee off and `sign_swap_transfer` signs that value as a plain transfer), `Fixed` for a contract call that spends exactly the quoted value (the quote keeps the chain's fee reserve back through `max_quote_value_with_fee_reserve`). OKX builds contract calls and is `Fixed`; a `Flexible` contract provider (the HyperCore bridge) quotes the full balance and is fitted at Confirm like any `Flexible` max, since the contract spends exactly the quoted value. Where the network fee is the whole cost of the transaction (`swapper::fees::max_amount_spends_all_but_fee`, which lives beside the reserve table because both are the swap's policy, not the chain's), the confirm load fits a `Fixed` max swap to `available - fee` through `max_swap_fit` and re-quotes at that value with `GemSwapService::requote_at`, so the reserve never becomes dust; elsewhere the reserve stays because the network charges rent or forwarding the fee does not show. A `Flexible` max is fitted the same way on every network, to the spendable balance less the fee that signing takes off, because a provider that holds the swap to a minimum output (THORChain's memo limit) refunds it when that minimum was quoted for the full balance. Whether a max is fitted is the provider's answer, `GemSwapper::leaves_no_dust` (the same rule quote ranking uses), never the shape of the data: an exact-amount provider that sends a transfer (Swaps.xyz, Bridgers on XRP, Near Intents from HyperCore) keeps its reserve. The fitted transfer is loaded again like the first one, so the scan, the memo check and the fee see the data that is signed, including a new deposit address. A held quote is fitted once; after that a fee move fits it again only when the amount no longer fits, so a cross-network provider is not asked for a new deposit on every refresh. When the provider refuses the fitted amount as below a minimum above that amount, the minimum is written into the held quote's `min_from_value`, so the amount check's `BelowSwapMinimum` shows it; any other refusal fails the load rather than keep data quoted for another amount. The confirm header's pay leg shows the amount the fee load settled on, so a deposit swap shows what leaves the wallet. Everything the confirm screen does for a swap — the held `ConfirmSwapQuote`, its lifetime rule, the max fit and the permit signing — lives in `services/confirm/swap.rs`; `transfer.rs` keeps the generic submit.

Quote order is a policy, not a sort: `swapper::ranking::rank_quotes` orders by output and then applies the `QuotePreference`s from `config::quote_preferences()` in order. The one preference today, `DustFreeMaxAmount { tolerance_bps }`, moves a quote that leaves nothing behind (a `Flexible` provider, or a `Fixed` one on a network where the fee is the whole cost) to the front of a max swap of a native coin when it is within the tolerance of the best output. A new preference is a variant with its own rule and test.

The signer's convention must be explicit and tested. HyperCore reduce orders interpret direction as the position direction; flipping it builds the wrong reduce-only side. Compare the signer and its vectors before resolving an app disagreement. Simplifying a record must preserve every transaction-critical input.

### FFI has a maintenance cost

After replacing a path, check callers on both apps, including extension wrappers and implicit receiver calls, and match the receiver when methods share a name; what the replaced export then owes is in [no trivial exports](#no-trivial-exports). Platform ports implemented by the apps are different: Core is their caller.

Types and conversions may become redundant after un-exporting a method. `Gem` names the records, enums and services gemstone declares for the apps; a domain type the apps receive through `#[uniffi::remote]` keeps its own name (`TransferAmount`, `SignerError`), and a `Gem` alias or field-for-field copy of a domain type carries no meaning of its own, so reuse the domain type instead. Do not expose an API solely so a mock can reconstruct the production result.

Use the existing [typed field transport](#field-types) and [generation contract](#ownership-is-not-transport) when removing redundant wrappers.

### Tests follow the rule's owner

App tests that mocked the decision could pass while Core was wrong. Follow [§ 10](#10-tests); test ordering when it is the contract, not merely an implementation detail.

### Chain families remain families

A family member keeps the family `ChainType`. Giving an EVM chain its own type forces exhaustive switches, wallet namespaces, and fee behavior to treat it as a new family. Use `ChainConfig` or the chain crate for actual per-chain differences. Follow the [New Chain Checklist](../core/skills/new-chain-checklist.md) for implementation.

## 14. Repo-wide choices that are not obvious from the code

Understand the rationale before changing one of these. Code-style exceptions belong in the platform skills, not here.

### Gemstone is bundled locally

Gemstone (the Rust-to-mobile bridge) is built and bundled from source rather than fetched as a prebuilt package. This ensures the mobile apps always link against the exact Core revision in the repo and avoids version drift between Core logic and mobile bindings.

### iOS has three Gemstone packages, one per layer

Each package is one layer, and Android has the same three:

| Layer | iOS | Android | Depends on |
|---|---|---|---|
| Generated UniFFI bindings | `Gemstone` (generated `Gemstone.swift`) | `:gemstone` | nothing app-side |
| Core ↔ app mappings, formatters, conveniences on the generated service protocols | `GemstonePrimitives` | `gemcore` | bindings + `Primitives` |
| Adapters: Core store traits over the native store, keystore and signer, device, push, gateway, stream observers | `GemstoneServices` | `data/services/gemstone` | mappings + `Store`, `Keychain`, `SystemServices`, `NativeProviderService` |

They stay separate. Hand-written code in `Gemstone` would sit beside a 100,000-line file that is regenerated. Folding the mappings into the adapters would make every screen and `PrimitivesComponents` depend on the keystore, the store and the network, and the keystore stays in its layer (`scripts/check-boundaries.toml`). A feature takes the bindings and mappings; from the adapter layer it takes only the observation ports (`ObservablePreferences`, `PerpetualObservable`, `ObservableSupportTyping`, `BiometryAuthenticatable`), and the store adapters are built only in `ServicesFactory`.

### Generated models + UniFFI for code generation

`just generate-models` writes the Swift and Kotlin models for the primitives types that derive `Model` (`core/bin/generate/src/models.rs`); UniFFI generates FFI bindings. Both run from `just generate`. The models cover pure data the apps store and pass around, while UniFFI handles the full FFI bridge (functions, callbacks, async). Do not consolidate them.

### Android distribution channels come from one matrix

`android/gradle/channels.gradle.kts` defines every channel (google, universal, solana, emerald, fdroid) and what each one links or sets: the push module (FCM or stub), the review module (Google or stub), ProGuard rules, update URL, and ABIs. Channels exist to satisfy different store and partnership constraints, so do not remove one or assume Google-only distribution.

The active channel is resolved once per Gradle invocation by `selectChannel()`: `-Pchannel=<name>` first, then inference from an `assemble<Channel>`/`bundle<Channel>` task name, then `google`. `fdroid` is the only channel that drops Firebase and Google services, and it is always built alone with `-Pchannel=fdroid` (`android/reproducible/fdroid/build.sh`). Add or change a channel by editing the matrix only. Do not reintroduce `System.getenv` feature reads or hand-written product flavors: a second selector has to be hand-synced with the matrix, and an F-Droid build that misses its flag silently links Firebase, which the F-Droid scanner rejects.

### Rust build cache: mbx locally, sccache in CI

Developer machines use mbx through its Cargo shim (see [Core setup](../core/skills/setup.md)); CI keeps sccache with the GitHub Actions cache backend (`RUSTC_WRAPPER: sccache` in the workflows, `mozilla-actions/sccache-action` in `.github/actions/setup-rust-ci`). mbx shares compiled artifacts across worktrees and manages target storage and pruning. CI's cache is independent of developer machines; changing local cache setup does not authorize changing CI caching.

### Core source lives in this repository

`core/` is tracked source in this repository, not a Git submodule. Changes to Core and the mobile apps should land together when shared behavior, generated models, or bindings need to stay aligned.

### Number parsing: human input vs machine strings

Amount strings come from two sources that must be parsed differently. Confusing them silently corrupts amounts on locales that group thousands with a dot (de, it, es, nl, pt-BR, da), where `"1.234"` means 1234, not 1.234. Pick the parser by the source of the string, never by convenience.

- **Human input** (text a person typed into a field) is parsed by Core. `GemNumberFormat` (`core/gemstone/src/services/amount/model.rs`) carries the device's decimal separator, and its `plain` method and the amount rules own the separator, grouping, leading-zero and Unicode-digit rules (`plain_number` and `value_from_input`). The apps pass the text and the device's decimal separator and nothing else: iOS `NumberInput.plain/.double` (`ios/Packages/GemstonePrimitives/Sources/NumberInput.swift`), Android `String.plainInputNumber()` / `parseInputNumber()` (`android/gemcore/src/main/kotlin/com/gemwallet/android/math/NumberParser.kt`). A typed value that feeds a Core rule goes to that rule as text with the number format, and the rule parses it (`GemCustomFee::estimate` takes the typed rate), so no app holds a parse whose failure it has to swallow. A Core session that keeps typed text keeps the decimal separator it was created with (`GemAmountSession`, `GemFiatSession`, `GemSlippageSession`, `GemAutocloseSession`) and reads the text only through `plain_number` or `value_from_input`, never with `str::parse` on the raw text: the fiat amount parsed its text itself and rejected every amount typed on an Arabic keyboard. Never read typed text with `Decimal(string:)`, `Double(_:)` or `BigDecimal(_)`: those miss grouping separators and non-Latin digits, so an Arabic or Persian keyboard reads as no amount at all and `"1.234"` in a dot-grouping locale reads 1000x too low. Text with no digit normalizes to an empty string, which every caller treats as no amount.
- **Machine strings** (QR/payment-link amounts, API/exchange payloads, anything the app did not get from a keyboard) never reach the input parser: Core decodes them and hands the apps typed values. If one has to be read app-side, parse it locale-independently — a machine string always uses `.` as the decimal point.
- **Writing into a field.** Text in an editable number field is human input the moment it lands there, so whatever the app puts into one — a payment-link amount, the max, a suggestion — is written in the device's format. Core hands over a number (an atomic `GemBigInt`, as `GemAmountInput.prefill` carries, or an `f64`), and the app renders it with `GemNumberFormat`'s `input_text` or `value_text` (iOS `NumberInput.format()`, Android `numberFormat()`). A machine string never goes into a field as is, and Core returns text meant for a field only when it took the separator (`GemAutocloseSession::input_text`). A `"0.001"` placed in a comma-decimal field reads back as 1: #727 fixed the scan-to-confirm parse, but the amount-screen prefill wrote the raw string until it crossed as a number.
- **Amounts Core formats for notifications** (`number_formatter::ValueFormatter`, `ValueStyle::Auto`, used by the daemon pusher, the staking rewards notifier and in-app notifications) keep two decimals above one and four significant digits below it, dust included: a push title has no room for `0.000040036032429186 ETH` (issue #1155), so it reads `0.00004003 ETH`. The app list formatters keep full precision for dust on purpose; that is a screen with room, not a title.

### iOS localization compiles to String Catalogs, accessors are generated in Core

The localization generator writes one `.xcstrings` String Catalog per table (app, InfoPlist) instead of per-language `.lproj/*.strings` files, and generates the typed `Localized.swift` accessor itself. SwiftGen is not used. Two constraints drove this:

- Xcode 26 can generate catalog symbols natively, but they are internal to the owning target; `Localization` is a shared SPM package consumed across the app, so the public accessor surface must be generated by our tooling.
- The historical dotted iOS keys (`common.cancel`) cannot be derived from the underscore Fluent IDs (`common_maximum_value` vs `common.maximum_value`); the committed `Localizable.xcstrings` is the source of that mapping, which the generator reads back on every run. Do not delete the catalogs and regenerate from scratch — the dotted key mapping (and with it the `Localized.*` API) would be lost.

## Service map

### Screen services

The table locates the existing owners and consumers; it is not proof that a screen has completed migration. The session column names selected [state records](#a-screen-whose-state-changes-is-a-session); a dash means no session is recorded here. [TODO.md](TODO.md#screen-coverage-and-existing-infrastructure) records remaining work. Check both callers before changing a holder: pure value models, native observed reads, platform ports and parent-to-child dependencies are intentional, and a one-sided call is only an audit lead.

| Core service | Session | iOS | Android |
| --- | --- | --- | --- |
| `GemAddAssetService` | — | `AddAssetSceneViewModel` | `AddAssetViewModel` |
| `GemAddressDetailsService` | — | `AddressDetailsSceneViewModel` | `AddressDetailsViewModel` |
| `GemAmountService` | — | `AmountSceneViewModel` and its providers | `AmountViewModel`, `AmountPerpetualProvider` |
| `GemAppUpdateService` | — | `AboutUsSceneViewModel`, `RootSceneViewModel` | `AboutUsViewModel`; `AppUpdateCoordinator` behind `SyncAppUpdate`, `ObserveAppUpdateOffer` and `SkipAppUpdate` (keeps the start-up offer in memory for the store prompt in `AppViewModel` and the universal-APK banner in `InAppUpdateViewModel`) |
| `GemAssetDetailsService` | — | `AssetSceneViewModel` | `AssetViewModel` |
| `GemAssetSelectionService` | — | `SelectAssetSceneViewModel`, `WalletSearchSceneViewModel`, `AssetsResultsSceneViewModel` | `BaseSelectAssetViewModel` and its subclasses (+ `AssetsQuery`, `WalletSearchQuery`, `RecentActivityQuery`) |
| `GemChainService` | — | `ChainListSettingsSceneViewModel` (chain picker) | `ChainListSettingsViewModel`, `ContactChainSelectViewModel`, `ImportWalletTypeViewModel`, `AddAssetViewModel` |
| `GemChainSettingsService` | — | `ChainSettingsSceneViewModel`, `AddNodeSceneViewModel` | `ChainSettingsViewModel`, `AddNodeViewModel` |
| `GemChartService` | `GemChartSession` | `ChartSceneViewModel` (+ `PriceQuery`) | `ChartViewModel` (+ `PriceQuery`) |
| `GemCollectibleService` | — | `CollectibleSceneViewModel`, `ReportNftSceneViewModel` | `CollectibleViewModel` (+ `GetNftAssetDetails`, which composes `NFTAssetQuery` with `GemNftService.ensure_asset`) |
| `GemConfirmTransferService` | `GemConfirmation` (one confirmation in flight; it owns the screen's choices, its phase and the send it signs under one lock, because what it signs holds Rust-only data; an app calls a command and reads `snapshot()` again, and `prepare_submit(revision)` refuses a tap on a plan the screen no longer shows) | `ConfirmTransferSceneViewModel` (holds the `GemConfirmation` the factory opens) | `ConfirmTransferViewModel` |
| `GemContactService` | — | `ContactsSceneViewModel` | `ContactsViewModel` |
| `GemCurrencyService` | — | `CurrencySceneViewModel` | `CurrencyViewModel` (+ `GetCurrentCurrency`); `SessionCoordinator` behind `SetCurrentCurrency` (calls `set_currency` and updates the in-memory currency the session combines, which iOS hears through the `GemPreferencesObserver` that Android's `UserConfig`, behind the `ObservablePreferences` port, holds) |
| `GemDeviceService` | — | `RootSceneViewModel`, `AppLifecycleService`, `CurrencySceneViewModel` | `DeviceObserverService`, `DevicePushSettings` |
| `GemDeveloperService` | — | `DeveloperSceneViewModel` | `DeveloperViewModel` |
| `GemExploreService` | — | `ExploreSceneViewModel` | `ExploreViewModel` |
| `GemFiatQuoteService` | `GemFiatSession` | `FiatSceneViewModel` | `FiatViewModel` |
| `GemContactEditorService` | — | `ContactEditorSceneViewModel` (+ `nameService`) | `ContactEditorViewModel` (+ `GemNameServiceInterface`) |
| `GemNftService` | — | `CollectionsSceneViewModel` | `CollectionsViewModel` (+ `NFTQuery`) |
| `GemNotificationService` | — | `InAppNotificationsSceneViewModel` | `InAppNotificationsViewModel` |
| `GemNotificationsService` | — | `NotificationsSceneViewModel`, `SupportChatSceneViewModel`, `RootSceneViewModel` | `DevicePushSettings` behind `GetPushEnabled`, `SwitchPushEnabled`, `EnablePushForSupport`, `EnablePushForNewWallet` and `SetPushToken` (keeps the push-enabled state in memory for the Settings switch and `FCM`, asks for a new wallet outside the create and import view models and stores the FCM token); `RequestPushToken` is the FCM or stub flavor port |
| `GemPerpetualDetailsService` | — | `PerpetualSceneViewModel` | `PerpetualViewModel` (+ `PerpetualQuery`, `PerpetualPositionsQuery`) |
| `GemPerpetualService` | — | `PerpetualsSceneViewModel` (+ recent activity) | `PerpetualsViewModel` (+ `RecentActivityQuery`, `PerpetualsQuery`, `PerpetualPositionsQuery`, `PerpetualWalletBalanceQuery`) |
| `GemPortfolioService` | — | `PortfolioSceneViewModel` | `PortfolioViewModel` |
| `GemPriceAlertService` | — | `PriceAlertsSceneViewModel`, `AssetPriceAlertsSceneViewModel`, `SetPriceAlertSceneViewModel` | `PriceAlertsViewModel`, `AssetPriceAlertsViewModel`, `SetPriceAlertViewModel` |
| `GemReceiveService` | `GemReceiveSession` (the network list stays anchored to the asset the screen opened on) | `ReceiveSceneViewModel` | `ReceiveViewModel` |
| `GemRecentActivityService` | — | `RecentsSceneViewModel`, and `RecentAssetsViewModel` vended by `SelectAssetSceneViewModel` and `PerpetualsSceneViewModel` | `RecentsViewModel` (+ `RecentActivityQuery`) |
| `GemRecipientService` | — | `RecipientSceneViewModel` (+ `nameService`) | `RecipientViewModel` (+ `GemNameServiceInterface`) |
| `GemRewardsService` | — | `RewardsSceneViewModel`, `RewardsCodeViewModel` | `RewardsViewModel` |
| `GemServiceStatus` | — | `ServiceStatusSceneViewModel` | `ServiceStatusViewModel` |
| `GemSettingsService` | — | `SettingsSceneViewModel`, `PreferencesSceneViewModel`, `SecuritySceneViewModel` | `SettingsViewModel`, `PreferencesViewModel`, `SecurityViewModel` |
| `GemSignMessageService` | — | `SignMessageSceneViewModel` | `SignMessageViewModel`, `AuthRequestViewModel` |
| `GemStakeService` | — | `StakeSceneViewModel`, `DelegationSceneViewModel`, `EarnSceneViewModel`, `ValidatorSelectSceneViewModel` | `StakeViewModel`, `DelegationViewModel`, `EarnViewModel`, `AmountStakeProvider` |
| `GemSupportService` | — | `SupportChatSceneViewModel` (+ `SupportMessagesQuery`) | `SupportChatViewModel` (+ `SupportMessagesQuery`); sends go through `SupportMessagesCoordinator` behind `SendSupportMessage` |
| `GemSwapQuoteService` | `GemSwapSession` | `SwapSceneViewModel` | `SwapViewModel` |
| `GemTransactionDetailsService` | — | `TransactionSceneViewModel` | `TransactionViewModel` (with `WalletQuery`, `TransactionQuery`) |
| `GemTransactionsService` | — | `TransactionsSceneViewModel` | `TransactionsViewModel` |
| `GemWalletConnectService` | — | `WalletConnectorService`, `ConnectionsSceneViewModel` (+ `ConnectionsQuery`) | `ConnectionProposalViewModel`, `AuthRequestViewModel`, `ConnectionsViewModel` (+ `ConnectionsQuery`), `ConnectionViewModel` (+ `ConnectionQuery`); `WalletConnectCoordinator`, which restores `GemWalletConnectClient` at launch when the store has sessions |
| `GemWalletHomeService` | — | `WalletSceneViewModel`, `NetworkAssetsSceneViewModel` | `WalletViewModel`, `NetworkAssetsViewModel` (+ `AssetsQuery`); `GetWalletHomeState` (keeps the wallet home state, composed from `AssetFiatValuesQuery`, `PerpetualWalletBalanceQuery`, `BannersQuery`, `NFTQuery` and the `GetActiveAssetsInfo` rows, in memory from start for `WalletViewModel` and `AppViewModel`), `GetWalletAssets` (keeps the wallet's asset rows, read through `AssetsQuery`, in memory from start for the stored first frame of the asset, chart, stake and receive screens) and `GetActiveAssetsInfo` (keeps the wallet list rows built from them, warmed at start for `WalletViewModel` and `GetWalletHomeState`) |
| `GemWalletService` | — | onboarding and manage-wallet view models, and `WalletImageSceneViewModel` for the avatar (`WalletDetailSceneViewModel` exports the secret through `export_secret`) | `CreateWalletViewModel`, `ImportWalletViewModel`, `WalletsViewModel` (`set_current_wallet_id`, `delete_wallet`, `set_pinned`), `WalletDetailViewModel` (`rename`, `delete_wallet`, with `WalletQuery`), `SecretDataViewModel` (`export_secret`), `WalletImageViewModel` (with `WalletQuery`, `NFTQuery`); `GetAllWallets` (keeps the Core wallet sections, read through `WalletListItemsQuery`, in memory for `WalletsViewModel`) |
| `GemWalletSessionService` | — | `RootSceneViewModel`, `NavigationRouter` | `AppViewModel`, `NotificationNavigation`; `SessionCoordinator` behind `GetSession`, `GetCurrentWalletId`, `GetCurrentCurrency` and `SetCurrentCurrency` (keeps the current wallet, observed through the stored wallet id and `WalletQuery`, and the currency set up from `GemPreferencesService` in one eagerly shared `StateFlow` that screens and coordinators read synchronously) |

### Composition and lifecycle services

These primarily serve Core composition or native lifecycle integration. Reuse them through the owning screen service where they supply a domain answer. Dependency-free rule objects, launch hosts and explicit platform/component ports retain [§ 7](#7-at-most-one-core-service-observed-reads-are-queries)'s exceptions; judge the responsibility and actual calls rather than the number of fields.

| Core service | Held by |
| --- | --- |
| `GemBalanceService` | composed by `app_start`, `asset_discovery`, `assets`, `confirm`, `fiat`, `navigation`, `payment`, `perpetual`, `receive`, `rewards`, `search`, `stream`, `swap`, `transaction_state`, `transactions`, `wallet_home`; the only writer of balance rows |
| `GemAssetsService` | composed by `app_start`, `assets`, `balance`, `confirm`, `fiat`, `receive`, `search`, `swap`, `transactions`, `wallet_connect` |
| `GemExplorerService` | composed by `address_details`, `assets`, `chart`, `confirm`, `nft`, `node`, `stake`, `transactions`, `wallet`, `wallet_connect` |
| `GemPriceService` | composed by `assets`, `chart`, `confirm`, `currency`, `explore`, `perpetual`, `portfolio`, `search`, `stream` |
| `GemStreamSubscriptionService` | composed by `assets`, `balance`, `stream`, `swap` |
| `GemSwapService` | composed by `assets`, `confirm` and `swap` |
| `GemSimulationService` | composed by `confirm` and `wallet_connect` |
| `GemScanService` | composed by `confirm` and `wallet_connect` |
| `GemSearchService` | composed by `assets` and `explore` |
| `GemFiatService` | composed by `fiat` and `stream` |
| `GemAssetDiscoveryService` | composed by `app_start` and `wallet_home` |
| `GemAvatarService` | composed by `nft` and `wallet` |
| `GemBannerService` | composed by `app_start`, `assets` and `wallet_home` |
| `GemAuthService` | composed by `rewards` |
| `GemConfigService` | composed by `app_start` and `app_update` |
| `GemWalletConfigurationService` | composed by `app_start` |
| `GemDeviceKeyService` | composed by `auth` and the device signer |
| `GemSubscriptionService` | composed by `device` |
| `GemAppStartService` | iOS `OnstartService`, Android `MainViewModel` — launch orchestration, not a screen |
| `GemConnectionService` | iOS `ConnectionStatusObserver`, Android `ConnectionStatusObserver`, whose refresh intervals view models observe through the `ObserveRefreshInterval` port |
| `GemWalletConnectClient` | iOS `WalletConnectorService`, Android `WalletConnectCoordinator` behind `PairWalletConnect`, `SyncWalletConnectSessions`, `DisconnectWalletConnection`, `ApproveWalletConnection`, `ApproveWalletConnectAuthentication` and `RespondWalletConnectRequest` — the WalletConnect relay protocol behind the connection screens, not a screen |
| `GemPerpetualStreamService` | `HyperliquidObserverService` on both apps; Android view models subscribe through its `PerpetualObserver` port |
| `GemTransactionStateService` | composed by `confirm`; tracked off-thread by the `TransactionStatusService` port on both apps |
| `GemSecurityService` | iOS `BiometryAuthenticationService` (used by `LockSceneViewModel`), Android `LockTimer` |

`GemNameService` is not a row in this table: it is the [shared-component dependency](#a-service-never-hands-out-another-service) that `AddressInputViewModel` and `NameRecordViewModel` take, and a parent passes it down beside its own service.

These searches locate possible concrete consumers or multiple owners. Inspect the calls before changing anything; exclude composition roots, previews, pure rule objects and dependencies passed only to children. A hit alone does not justify a wrapper.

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

Both apps consume the same Core decisions, but may reach them through different integration surfaces. The exceptions below explain those differences.

### Intentional platform differences and compatibility

These choices explain apparent parity gaps. They do not authorize copying shared decisions into the apps. Remaining migrations live in [TODO.md](TODO.md).

| Area | Contract |
|---|---|
| Authentication | Android gates secret reads at each call site and, when authentication is enabled, wraps the wallet-password keyset with a Keystore key that needs a recent device credential or strong biometric; iOS gates the secret read itself. The iOS app lock unlocks only after reading its access-controlled lock key through the context that passed authentication; Android unlocks on the prompt result. While the lock is on, iOS covers the app at once when it goes to the background and after a short grace when it stays inactive; the Face ID, passcode and notification permission prompts start only in `BiometryAuthenticationService`, protected `LocalKeystorePassword` reads and `GemstoneNotificationPermissions`, which mark them on the shared `SystemPrompt`; an inactive spell that one of them is part of stays uncovered until Gem is active again or goes to the background. Android draws a plain cover in Gem's background color in its own window when focus leaves every Gem window or Gem stops (`PrivacyCover`), with the biometric prompt and the notification permission request marked the same way, and keeps the saved recent apps preview hidden. On both, the cover never starts the lock period: it starts when Gem goes to the background (iOS) or stops (Android), and is checked once when Gem is active or starts again; Android checks it before Gem draws, so the cover comes off at once while the lock period has not passed. A new Android caller must request authentication. Wallet auth uses the Ethereum signature scheme (`AUTH_CHAIN`) on every chain; rejecting other schemes is intentional. |
| Refresh | Wallet home receives socket prices and refreshes on pull; it intentionally has no interval timer. Socket reconnect delay is capped at 30 seconds. `debugLog` and stream diagnostic logging compile out in release. |
| One-sided features | iOS support-image previews use `image_file`; Android uses post-search `sync_assets` and invalid-mnemonic highlighting. Developer tools may differ (`deeplink_url` on iOS, `platform_store` on Android). Add the counterpart only when the feature is required. |
| Equivalent integration | Both apps choose the collectible receive network through `GemSelectAssetType::ReceiveCollection`. Payment prefills reach iOS through `GemAmountTransfer::prefilled_amount` and Android through Core-built `GemRecipientNext::Amount` carried in navigation. Perpetual banners use native navigation on each app; both observable preference adapters call `GemPreferencesService.set_perpetual_enabled`. |
| Platform authentication outcomes | iOS uses `GemAuthPromptOutcome.is_cancelled`; Android uses `retry_delay_milliseconds`. They ask different questions of the same Core result. |
| Notifications | Android's adapter retains application context for permission status and system settings (`FLAG_ACTIVITY_NEW_TASK`); the permission request itself runs through the activity collector. |
| Hidden features | Earn exists on both apps behind `EARN_OFFERED` in [`config/stake.rs`](../core/gemstone/src/config/stake.rs). Its flag-disabled screens and services remain live code. |
| Compatibility cleanup | Keep Android's config-store auth fallback in `TinkGemPreferences` and the dated iOS `FileMigrator` moves until install-base evidence allows removal. The singular devices transaction route is dated after 2026-11-15; the bare `zh` locale supports installed clients. A date alone is not proof that removal is safe. |
| Build and styling exceptions | iOS styles swap-again only on iOS 26. Android disables selected lint tasks for UniFFI-generated Kotlin. |
| Stream diagnostics | Status sections, concurrent endpoint checks and latency outcomes come from `GemServiceStatus`. The existing `GemStreamConnection` port supplies iOS ping/pong timing and Android’s latest WebSocket upgrade timing (updated on reconnect); native apps render shared latency rows. |
| Provider limitation | The TON verified-collection allowlist stays hardcoded until an authoritative source is available. |

Different export usage is not evidence of duplicated policy. Android already gets fee assets and swap quotes from Core records, observes the current wallet through its session store and checks releases through `check`. iOS receives rejection errors from `process_request`, projects `AssetBasic` from an existing `AssetFull`, and reads connection status through its component extension; only Android needs `chain_from_caip2`. Check the actual path before adding calls for symmetry.

A test, a mock or a preview is not a caller: an export only they read is trimmed, and the fixture is built literally or from the list form (`just check-ffi` reports the rest). The exception is a test double that has to answer as Core does, such as the confirmation doubles that ask `confirm_error_info` for their error sheet; the check names those. Nested fields are callers too, and the keystore `preview_import` fixtures must migrate under X172 before its export is removed.
