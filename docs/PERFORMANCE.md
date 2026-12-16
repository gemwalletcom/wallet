# Performance

## Goal

Wallet, asset, transaction, confirmation, and swap screens should feel immediate on iOS and Android: no freezes, smooth transitions and scrolling, responsive typing, and refreshes that keep content usable.

Core owns domain logic and orchestration; apps own rendering, observation, and navigation. Fix the layer causing the delay. Follow [Architecture](ARCHITECTURE.md), the [screen-service map](ARCHITECTURE.md#screen-services), and [Security](../skills/security.md).

## Principles

1. **Keep heavy work off the UI thread.** Network calls, storage, JSON and image decoding, large sorts, and transaction preparation must not block rendering. An `async` function does not guarantee background execution; check the actual thread, including FFI callbacks.
2. **Render prepared state.** Keep SwiftUI `body`, Compose composition, and row getters cheap. Prepare display values when their inputs change. Update affected rows instead of rebuilding the whole screen. Moving work off the main thread must not split one update: parts of a screen derived from the same input arrive in one emission, and the first frame still comes from data the app already holds, so nothing shows empty or out of step for a frame.
3. **Reduce FFI work.** FFI is the Swift/Kotlin ↔ Rust boundary. Return coherent screen or section records, batch related reads, decode once, and avoid a call per property per render. Measure conversion and copying as well as Rust execution; keep payloads bounded.
4. **Run independent work in parallel.** Start independent requests together in the existing owner, fetch shared inputs once, and bound concurrency. Preserve real dependencies and required transaction ordering. Verify overlap in a trace. A burst to one host shares one connection: see [Connections and streams](#connections-and-streams).
5. **Show useful content early.** Render available local data while refreshing. Optional charts, images, or metadata should not delay the main content. Show loading and errors honestly; cached data is not newly verified data.
6. **Keep scrolling stable.** Use lazy lists, bounded pages, stable row IDs from Core (never a position or a printed value), and fixed image placeholders. Preserve scroll position and focus during updates. Reuse formatters, downsample images, and avoid full-list sorting on every price tick. Value changes (prices, balances, fiat totals) keep their numeric-text animation: it is intended product behavior, not a cost to remove; animate only the changed value, never the whole list or row layout. Ask for the next page before a fast fling reaches the end: see [Transaction lists](#transaction-lists).
7. **Stop obsolete work.** Cancel old requests and release screen observers. Reject late results for a previous wallet, asset, amount, or quote even when cancellation is unavailable. Keep required transaction tracking alive through its service after the screen closes.
8. **Reuse existing refresh and cache policies.** Avoid duplicate requests, unnecessary writes, and new polling timers. Bound caches and invalidate derived values when their inputs change. For swap, cached routes are hints only; quotes, prices, balances, approvals and transaction data are never cached, and every quote uses the current amount and live chain state.
9. **Build for speed at a sensible size.** Release Core saves size only where that costs no noticeable speed, from one profile both apps read: see [Build profile](#build-profile).
10. **Preserve correctness.** Performance changes must retain amount, recipient, chain, fee, simulation, approval, authentication, and signing checks. Prevent duplicate sends and stale selectable quotes. Return after broadcast and recording the pending transaction; track chain finality in the background.

## Connections and streams

Cold start: Core sends the same burst on both apps; only the client underneath differs.

```mermaid
flowchart LR
    subgraph Core["Core, same on both apps"]
        RUN["App start run()<br/>config, device sync, banners"]
        REF["Wallet refresh<br/>balances, assets, transactions"]
        STREAM["Price stream"]
    end
    ICONS["Asset icons"]
    POOL["Android: one OkHttp pool, sync execute()<br/>iOS: URLSession.shared, QUIC"]
    WS["Android: OkHttp WebSocket, HTTP/1.1<br/>iOS: new URLSession per connect"]
    IMG["Android: Coil client, own pool<br/>iOS: ImageLoader, own session"]
    API["api.gemwallet.com"]
    NODES["gemnodes.com/chain"]
    STREAMHOST["api.gemwallet.com<br/>/v1/devices/stream"]
    ASSETS["assets.gemwallet.com"]
    RUN --> POOL
    REF --> POOL
    POOL --> API
    POOL -->|"per chain"| NODES
    STREAM --> WS --> STREAMHOST
    ICONS --> IMG --> ASSETS
    style POOL stroke:#1d2bd8,stroke-width:3px
```

A burst to one host at cold start, measured the same way on both apps.

```mermaid
sequenceDiagram
    participant Core as Core burst
    participant Android as Android OkHttp
    participant iOS as iOS URLSession
    participant Host as Each host
    Core->>Android: requests at the same instant
    rect rgba(29, 43, 216, 0.12)
    par request 1
        Android->>Host: TCP + TLS, kept
    and request 2
        Android->>Host: TCP + TLS, closed
    and request 3
        Android->>Host: TCP + TLS, closed
    end
    end
    Core->>iOS: requests at the same instant
    iOS->>Host: one QUIC connection
    Note over iOS,Host: the other requests wait for it, then share it
```

The price stream opens every connection fresh, then waits twice before its first prices.

```mermaid
sequenceDiagram
    participant App
    participant Edge
    participant Server as API server
    rect rgba(29, 43, 216, 0.12)
    App->>Edge: new TCP + TLS, GET /v1/devices/stream
    Edge->>Server: new connection
    end
    Server->>Server: verify signature, look up device
    Server-->>App: 101 Switching Protocols
    Server->>Server: subscribe device channel
    Server-->>App: missed events
    App->>Server: subscribePrices
    Server->>Server: read prices and rates, subscribe assets
    Server-->>App: first prices
    Note over App,Server: a REST call to the same host reuses pooled connections instead
```

## Transaction lists

Activity, asset and perpetual lists on iOS. Every trigger re-reads the whole window, from row 0 to the current limit.

```mermaid
flowchart LR
    T1["Near the end<br/>window grows"] --> Q
    T2["DB write<br/>refresh, stream, pending"] --> Q
    T3["Open or filter<br/>runs on main"] --> Q
    subgraph BG["Background: GRDB reader"]
        Q["Refetch rows 0 to limit"] --> M["Swift mapping<br/>metadata JSON, BigUInt"] --> R["Rust transactionRows<br/>every row"] --> S["Date sections"]
    end
    subgraph MAIN["Main thread"]
        V["Value set<br/>no dedupe"] --> B["Scene body"] --> D["List diff<br/>all rows, all sections"] --> C["New cells<br/>row body"]
    end
    S --> V
    style T1 stroke:#1d2bd8,stroke-width:3px
    style D stroke:#1d2bd8,stroke-width:3px
```

What one row does each time it appears, on the main thread.

```mermaid
flowchart LR
    ROW["TransactionView body<br/>builds listItem every render"] --> BADGE["Chain badge<br/>bitmap in a clipped circle"]
    ROW --> TITLE["Title and address<br/>one line, fixed row height"]
    ROW --> TAG["Pending tag<br/>ViewThatFits + spinning ProgressView"]
    ROW --> AMOUNT["Amount<br/>number formatted in body"]
```

## Build profile

Core runs every row, number, quote and signature in both apps, so how it is compiled sets a floor under every screen. Debug and release aim at different things on purpose:

| | Debug (local work) | Release (shipped apps) |
|---|---|---|
| Goal | Build time | Speed of use at a sensible size |
| Optimization | none, except the key-derivation crates, so unlocking a wallet stays usable | balanced (`opt-level = "s"`): smaller than `z`, close to `3` in speed |
| Link-time optimization | off, incremental | `fat`, one codegen unit |
| Debug info | line tables only | none |
| Defined in | `[profile.dev]` in [`core/Cargo.toml`](../core/Cargo.toml) | [`core/gemstone/.cargo/config.toml`](../core/gemstone/.cargo/config.toml) |
| Same on both apps | yes, the workspace manifest applies wherever Cargo runs | yes, both build scripts run Cargo from `core/gemstone` |

Cargo reads `.cargo/config.toml` from the directory it is started in, not from the manifest it builds, so any new build path for Core must start Cargo from `core/gemstone`.

Why release uses `s`, measured on 2026-10-05 on an Android arm64 emulator (median of 3 runs) with the shipped settings and only the optimization level changed. The first three rows are the app's own Core calls; a mid-range phone takes roughly 3–5× longer than these figures.

| | Smallest (`z`, Android until then) | Balanced (`s`, chosen) | Fastest (`3`, iOS until then) |
|---|---|---|---|
| Activity: build 1,000 transaction rows | 2.66 ms | 1.16 ms (2.3× faster) | 1.11 ms |
| Wallet import: derive 57 chain accounts | 13.4 ms | 9.1 ms (32% faster) | 8.2 ms |
| Wallet unlock: decrypt the secret | 16.2 ms | 14.7 ms (10% faster) | 12.8 ms |
| JSON parse and serialize, 385 KB × 200 | 176 ms | 131 ms (26% faster) | 114 ms |
| Amount formatting, 400k values | 572 ms | 327 ms (43% faster) | 319 ms |
| Core library, installed | 23.7 MB | 22.1 MB (−7%) | 26.7 MB |
| Core library, compressed download | 8.4 MB | 8.1 MB (−4%) | 10.3 MB |
| Release build of Core | 205 s | 236 s | 297 s |

`s` keeps nearly all of `3`'s speed where it matters most (Activity rows, formatting) and is smaller than `z`; `3` would add 2.2 MB to the download for at most a further 10–15% on key derivation and parsing. `z` is never worth it: it is both the slowest and, with the symbol table Android keeps, not even the smallest.

## Primary screen checks

The owner column is where the work actually happens now: a journey that misses a target is fixed there, not in the view model that reads it, and a fix lands for both apps at once.

| Screen | Owner | What to verify |
|---|---|---|
| Wallet | [`GemWalletHomeService`](../core/gemstone/src/services/wallet_home/mod.rs) — `refresh` joins balances and discovery | Show cached assets promptly. Refresh balances and discovery concurrently. Scroll during price updates and switch wallets during refresh without showing stale data. |
| Asset | [`GemAssetDetailsService`](../core/gemstone/src/services/assets/details.rs) — `refresh` joins the per-step loads and records each failure | Load independent chart, history, and metadata work concurrently. Keep the header usable and scrolling stable while results arrive. Test rapid chart-range changes. |
| Transactions | [`GemTransactionsService`](../core/gemstone/src/services/transactions/mod.rs) with the app's observed store read, grown a page at a time by [`GemListWindow`](ARCHITECTURE.md#a-long-list-observes-a-growing-window) | Load bounded pages, preserve row position during status updates, and avoid rebuilding the full history. Test pagination, filters, and repeated detail navigation. |
| Confirmation | [`GemConfirmTransferService`](../core/gemstone/src/services/confirm/mod.rs) and its `GemConfirmation` | Overlap independent state, fee, and simulation work while respecting their dependencies. Keep controls responsive. Test slow preload, fee changes, errors, authentication cancellation, and repeated send taps. |
| Swap | [`GemSwapSession`](../core/gemstone/src/services/swap/session.rs) — it owns the debounce, the refresh interval and which quote is selectable | Update typing immediately and debounce quote requests through the existing policy. Run eligible provider requests concurrently. Test amount edits, Max, pair reversal, slippage, failed providers, cold/warm routes, and swap-to-confirm navigation. Only current, valid quotes may be selected. |

## Initial targets

Targets, not measurements: nothing has been profiled against them on a physical device and no automated gate enforces them. Establish a baseline per platform and device. p95 means 95% of samples finish within the target.

| Metric | Target |
|---|---|
| Tap, typing, or refresh feedback | p95 ≤ 100 ms to the first visible response |
| Warm screen with local data | p95 ≤ 200 ms to useful content |
| Applying a received update | p95 ≤ 100 ms from result arrival at the app boundary to the displayed frame |
| Scrolling and transitions | At least 99% of frames meet the active display deadline; investigate every reproducible visible hitch |
| Repeated navigation | No sustained growth in retained screens, tasks, observers, or requests after settling |

A frame interval is about 16.7 ms at 60 Hz or 8.3 ms at 120 Hz; the UI thread has only part of that time. Measure network-dependent readiness separately from immediate feedback. Keep cold and warm results separate, and compare each platform using its own frame metrics.

## How to test

1. **Choose a journey.** Use the table above and deterministic test wallets. Cover empty, typical, and large datasets; fast, slow, offline, failed, and out-of-order responses. Use no real funds or secrets.
2. **Measure on devices.** Simulators and emulators reproduce issues; only physical devices give evidence. Use release-like builds on an older supported and a current physical device per platform. Keep device, OS, data, network, cache state, power mode, and temperature comparable between baseline and candidate.
3. **Capture a baseline.** On iOS, use Instruments Time Profiler, Hangs/Hitches, and SwiftUI analysis. On Android, use Macrobenchmark frame metrics and system traces. Trace UI work, FFI conversions and calls, storage, RPCs, and lock waits to find the delay.
4. **Repeat under load.** For warm timings, start with 5 warmups and 30 measured runs. Scroll for 30 seconds during data updates and repeat navigation 20 times. Test rapid input changes, cancellation, wallet switching, and background/foreground. Reset state deliberately for cold runs.
5. **Fix and compare.** Change the responsible owner, then repeat the same scenario. Compare median, p95, worst stalls, missed frames, FFI/request counts, and settled memory. Separate network wait from local work. Add deterministic tests for ordering and stale-result bugs.
6. **Check both apps.** Shared changes affecting these journeys need evidence from iOS and Android. Measure both apps with the same scenario and probe, even when the problem shows on one. Run the applicable [Quality Checks](../skills/quality-checks.md). Before release, exercise all five primary screens. A visible freeze, scroll jump, incorrect result, or security regression is a failure even if average timings improve.

Use [Maestro](../skills/testing-maestro.md) or native UI tests for journey correctness. Keep authentication enabled when measuring confirmation. Until a benchmark harness exists for a journey, record the manual profiler setup and steps.

Tool references: [Apple responsiveness](https://developer.apple.com/documentation/xcode/improving-app-responsiveness), [SwiftUI analysis](https://developer.apple.com/documentation/swiftui/performance-analysis), [Android Macrobenchmark](https://developer.android.com/topic/performance/benchmarking/macrobenchmark-overview), and [frame metrics](https://developer.android.com/topic/performance/benchmarking/macrobenchmark-metrics).

## Report with the change

- Journey, fixture, baseline and candidate commits, device, OS, build, network, and cache state.
- Exact commands or profiler setup, sample count, before/after measurements, and trace location.
- Cause, owning layer, fix, correctness checks, and any skipped scenarios or platform gaps.

Keep traces free of keys, seed phrases, authentication tokens, signing payloads, and identifying wallet data. Report unmeasured performance as unverified.
