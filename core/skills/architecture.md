# Architecture

Use when adding or changing a provider, mapper, repository, RPC client, or UniFFI-exposed type.
## Key Principles

- One crate per blockchain with the unified RPC client pattern; family crates stay chain-agnostic (see [New Chain Checklist](new-chain-checklist.md))
- UniFFI-exposed APIs are designed for mobile: `Send + Sync`, no lifetimes, typed errors
- `BigDecimal` / `BigUint` for financial values, never floats
- async/await on Tokio throughout
- Diesel ORM with automatic migrations for backend storage
- Mobile performance matters: batch RPC calls and avoid chatty request sequences

## Provider and Mapper

When adding or refactoring multiple providers, keep sibling implementations consistent with [fiat providers](../crates/fiat/src/providers/) and [price providers](../crates/prices/src/providers/): one directory per provider, a thin `mod.rs` for module declarations and re-exports, `provider.rs` for the shared trait implementation and orchestration, and `mapper.rs` for pure transformations. Compare all affected siblings during review so one provider does not accumulate a different layout or contract.

Share traits and configuration types at the family level. Reuse existing clients and nested config structs instead of duplicating wrappers or flattened configuration. Add provider-local client, target, model, and testkit modules only when needed; remove unused fields, imports, dependencies, and exports. Do not create empty modules or unsupported trait methods merely to match another provider's file list.

Each chain crate has a `provider/` directory with the `chain_traits` implementations. A provider method fetches raw RPC data and hands it to a pure function in the sibling `*_mapper.rs` file, which returns the domain type. Mappers are unit-tested with fixtures; providers are covered by gated live tests.

Keep network calls, response assembly, and provider-specific orchestration in the client/provider layer. Put deterministic response-to-domain transformations and reusable pure calculations in the mapper or owning domain type.

Do not substitute network-wide data for provider-specific policy. A public chain queue, fee, or contract value does not establish a provider's batching, liquidity, minimum, or completion behavior unless that provider contract explicitly derives from it.

Reference: `crates/gem_hypercore/src/provider/balances.rs` and `balances_mapper.rs`.

## Backend Layers

`api` and `daemon` are transport, `services` orchestrates, domain crates decide, infra crates reach our own systems.

- `api` routes and `daemon` consumers, workers and parser decode input, call a service, and map the result. They hold no queries or business rules.
- `services` owns every backend use case: load from storage or cache, call domain crates, save, publish. `Services::new(settings)` builds the backend graph for both apps. Each table has one writing module; other modules call it.
- Domain crates (`fiat`, `nft`, `prices`, `swapper`, chain crates, …) hold pure rules and stateless third-party provider clients. They take and return `primitives` types and receive config values as parameters.
- Infra crates (`storage`, `cacher`, `streamer`, `search_index`, `pusher`) reach Postgres, Redis, RabbitMQ, Meilisearch and Gorush with `primitives` in and out and no business rules. Only `services` depends on them; `just check-boundaries` enforces it.
- Consuming is transport and stays in the apps: RabbitMQ queues in daemon consumers (`streamer` readers and `run_consumer`, the one infra dependency the daemon keeps) and the api websocket's Redis pub/sub subscription. The consumer passed to `run_consumer` and all publishing come from `services`.
- A database transaction closure is sync: fetch from providers first, then open the transaction.
- Consumers receive narrow traits for the provider and infrastructure operations they use. Concrete adapters stay in the composition root; do not add a generic forwarding port that merely mirrors an infrastructure client.
- A use case that rejects requests for business reasons returns a typed service error ([`FiatServiceError`](../crates/services/src/fiat/error.rs), [`RewardsServiceError`](../crates/services/src/rewards/error.rs)); the API maps each variant explicitly. The boxed `ApiError` fallback only maps storage, cache and upstream failures.

## Repository Pattern

PostgreSQL adapters reach the database through `Database::run(|client| …)`, or `Database::transaction(|client| …)` when several writes must commit together. The closure runs on a blocking thread with one pooled connection, so async workers never block on diesel. Put the queries of one unit of work in one closure and keep network calls outside it. Storage-level repository traits are implemented on `DatabaseClient` and take and return `primitives` types; row models, `sql_types` wrappers and `schema` stay `pub(crate)` to `storage`. When no primitive fits (surrogate ids, partial projections), return a small plain struct from the repository module (`DeviceRecord`, `PriceAsset`). Resolve surrogate keys inside storage; business logic stays in the service that composes the repositories.

A service receives an async repository port for the operations it uses rather than holding `Database` or `DatabaseClient`. Its PostgreSQL adapter owns `Database`, imports the storage-level repository traits and preserves each existing `run` or `transaction` unit. One domain module has one `repository::Repository`; reuse and extend it only for operations with current consumers rather than making a forwarding trait per service. [`assets::repository`](../crates/services/src/assets/repository.rs) is the example. Only these adapters (`repository.rs`, or a `repository/` module) and `backend.rs`, which owns the pool, touch `Database`, `DatabaseClient` or storage-level repository traits; `just check-boundaries` enforces it. When a unit interleaves reads, a rule and a write, the adapter keeps the unit and calls the rule from domain or service code; when it only reads, it returns the facts and the service decides.

No function outside `storage` takes a `DatabaseClient`: only an adapter's `run` or `transaction` closure holds the client. A helper that takes it hides queries behind its name and ties its rule to Postgres. Queries that always go together become one storage-level repository method; a decision (a time window, a fallback, a validation) is a pure domain or service function over what the closure read; a read, rule and write unit stays in its port method's closure.

Storage repositories and service ports name every method with one of five verbs: `get_` reads (a count, a sum or a yes or no too: `get_referrals_count_since`, `get_device_exists`), `add_` inserts, `set_` inserts or replaces a value or a set, `update_` changes fields and always takes `(filters: Vec<XFilter>, updates: Vec<XUpdate>)`, and `delete_` removes; a domain action is named by what it writes (`add_redemption`, `update_referral_verified`). One method serves each operation: an id is a filter (`AssetFilter::Ids`), so there is no id-based twin of a `_by_filter` method and no per-column method; when a call needs a new condition, add a variant to the repository's filter enum, which implements `QueryFilter` so reads and updates share one condition. `just check-boundaries` rejects any other verb.

Many processes write the same tables at once, so a write of several rows follows three rules:

- **One writer.** One method writes a row. A row calculated from others, such as an hourly chart average, is written in the transaction that writes its source and never again by a job.
- **One order.** Sort the rows by their unique key before the insert, upsert or loop. Two writers that lock the same rows in different orders deadlock, and Postgres cancels one of them. A `HashMap` or `HashSet` has no order: sort what comes out of it.
- **Only changes.** A write that often repeats what is stored skips those rows itself, with `.filter(column.ne(excluded(column)))`, or `is_distinct_from` for a nullable column. A row with a version, such as `last_updated_at`, compares only that. Take the changed rows from `.returning(…)` for the next step. Callers do not read first to check: the row can change in between.

[`prices_repository`](../crates/storage/src/repositories/prices_repository.rs) is the example.

### Repository injection example

Keep the domain repository, service and shared test double in separate files:

```text
services/src/
├── assets/
│   ├── repository.rs
│   └── asset_rank_updater.rs
└── testkit/
    └── asset_repository.rs
```

The domain's `repository.rs` owns one narrow async port and its PostgreSQL adapter. The port speaks primitives and use-case input records; only the adapter imports `Database`, `DatabaseClient` or storage-level repository traits:

```rust
#[async_trait]
pub(crate) trait Repository: Send + Sync {
    async fn enabled_assets_at_or_below(&self, rank: AssetRank) -> Result<Vec<AssetBasic>, DatabaseError>;
    async fn disable_assets_with_ranks(&self, changes: Vec<RankChange>) -> Result<usize, DatabaseError>;
}

pub(crate) struct PostgresRepository {
    database: Database,
}

#[async_trait]
impl Repository for PostgresRepository {
    async fn disable_assets_with_ranks(&self, changes: Vec<RankChange>) -> Result<usize, DatabaseError> {
        self.database
            .run(move |client| {
                changes.into_iter().try_fold(0, |count, change| {
                    let updated = client.update_assets(change.asset_ids, vec![AssetUpdate::Rank(change.rank.threshold()), AssetUpdate::IsEnabled(false)])?;
                    Ok::<_, DatabaseError>(count + updated)
                })
            })
            .await
    }
}
```

The service holds only the port, makes the domain decision and sends the resulting persistence changes through one repository call:

```rust
pub struct AssetRankUpdater {
    repository: Arc<dyn Repository>,
    classification_rules: AssetClassificationRules,
}

let count = self.repository.disable_assets_with_ranks(changes).await?;
```

Each domain module wires itself in its `services.rs`: the `impl Services` constructors for its clients, consumers and job group (`AssetsJobs`), all built from its one repository builder. `backend.rs` keeps only what every domain shares (settings, pool, config, cacher, stream producer). A call site never constructs the adapter:

```rust
pub(crate) fn assets_repository(&self) -> Arc<dyn Repository> {
    Arc::new(PostgresRepository::new(self.database()))
}
```

The reusable double lives in the crate testkit beside the other doubles, not inside a service test. It records every write and any read input the test needs to verify:

```rust
pub(crate) struct MemoryAssetRepository {
    candidates: Vec<AssetBasic>,
    ranks: Mutex<Vec<AssetRank>>,
    changes: Mutex<Vec<RankChange>>,
}

#[async_trait]
impl Repository for MemoryAssetRepository {
    async fn enabled_assets_at_or_below(&self, rank: AssetRank) -> Result<Vec<AssetBasic>, DatabaseError> {
        self.ranks.lock().unwrap().push(rank);
        Ok(self.candidates.clone())
    }

    async fn disable_assets_with_ranks(&self, changes: Vec<RankChange>) -> Result<usize, DatabaseError> {
        let count = changes.iter().map(|change| change.asset_ids.len()).sum();
        self.changes.lock().unwrap().extend(changes);
        Ok(count)
    }
}
```

Register and re-export the double from `src/testkit/mod.rs`, then import that shared type in the service test:

```rust
mod asset_repository;

pub(crate) use asset_repository::MemoryAssetRepository;
```

A service test supplies literal inputs, calls the real service and asserts the recorded repository interaction. A one-off double that delays or counts a single call may stay inline with that one test; a generally useful repository double belongs in `src/testkit`.

Reference: `crates/storage/src/lib.rs` (`Database`).

## Cacher Pattern

Redis is reached through cachers in the `cacher` crate, one `src/cachers/<name>.rs` per contract: a `…Cacher` trait with the async operations its consumers use and its `impl` on `CacherClient`. A cacher takes and returns `primitives` types, or a small plain struct from its module when none fits (`CachedFiatQuote`, `SafeScanTarget`). Keys, TTLs, serialization and pub/sub channels stay inside the crate: `CacheKey` and the raw client methods are `pub(crate)`. Because a cacher is already a narrow async port, a service receives `Arc<dyn …Cacher>` from the composition root directly, without a second domain port around it; decisions such as generated ids, defaults and what a missing entry means stay in the service. `Store` names persistence ports, not caches.

Reference: `crates/cacher/src/cachers/mod.rs`.

For cache-or-fetch operations, reuse `get_or_fetch_with_fallback` in `crates/cacher/src/cache.rs`: it returns a fresh value, fetches a replacement when the value is stale or missing, and returns the previous value when the refresh fails. `Cached<T>` stores the value and its update time together. The runtime duration controls freshness; the key's much longer Redis TTL controls retention. A failed refresh never rewrites the previous value or extends its freshness. A stored value in an older shape reads as missing and the next refresh replaces it, so a schema change keeps its key.

Website fee estimates have one writer: the transactions worker's per-chain `update_fee_estimates` job (`transactionsFeeEstimatesUpdateDuration.{chain}`, by default `1m` where fees move every block and users watch them, `15m` for Bitcoin's 10-minute blocks, `1h` where fees are fixed or change by governance, `1d` for Zcash's fixed ZIP-317 fee, `30m` otherwise). Each run fetches the chain's rates once, caches the full estimates with five-year retention, and stores the hour's `fee_estimates` row (the Normal transfer gas price and priority fee in the chain's rate unit, kept forever). `/chain/fee-estimates` and `/chain/fee-estimates/{chain}` only read the cache and never call nodes; `/chain/fee-estimates/{chain}/charts?period=` reads the history. Website chain pages request their own chain directly; overview and related-network rows read the aggregate.

## RPC Clients

- Follow [Architecture § 12](../../docs/ARCHITECTURE.md#12-a-clients-requests-are-one-enum-the-client-only-sends) for request targets, client responsibilities, deliberate transport exceptions, and reference implementations
- `gem_jsonrpc::JsonRpcClient` for blockchain RPC; `requests()` for several calls (one is sent plain, more as a batch); errors propagate as `JsonRpcError`
- `primitives::hex` for hex encoding, not `alloy_primitives::hex`; RPC calls take hex strings directly, avoid double encoding
- Never wrap an immutable request client in a shared `Mutex` or hold that client lock across network or database I/O. Use mutexes only for narrowly scoped mutable coordination

## UniFFI

Wrap external models with `#[uniffi::remote(Record)]` on a type alias instead of a duplicate struct plus `From` impls. Reference: `gemstone/src/transfer_amount.rs`.

Fallible foreign methods return `Result`; their error type converts unexpected callback errors into a declared variant instead of panicking. App callbacks map known platform errors, such as offline failures, and let UniFFI forward unexpected errors to this fallback. Keep shared errors such as `AlienError` remote and implement `From<uniffi::UnexpectedUniFFICallbackError>` in the owning crate behind an optional UniFFI feature enabled by gemstone. Gemstone-owned errors implement the same fallback directly.

An exported object that keeps state behind a `Mutex` reads it once per call into a local and derives the whole answer from that snapshot. A guard created inside a larger expression, such as one field of a struct literal, lives until the expression ends, so a later field that locks the same mutex again blocks the calling app thread forever.

## Shared Utilities

- `U256` <-> `BigUint`: `u256_to_biguint` / `biguint_to_u256` in `crates/gem_evm/src/u256.rs`
