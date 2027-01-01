# Architecture

Use when adding or changing a backend service, repository, API route, or daemon job. [Cachers](cachers.md) covers Redis, and [Providers and Bindings](providers-and-bindings.md) providers, RPC and UniFFI.

## Backend Layers

`api` and `daemon` are transport, `services` orchestrates, domain crates decide, infra crates reach our own systems.

- `api` routes and `daemon` consumers, workers and parser decode input, call a service, and map the result. They hold no queries or business rules.
- `services` owns every backend use case: load from storage or cache, call domain crates, save, publish. `Services::new(settings)` builds the backend graph for both apps. Each table has one writing module; other modules call it.
- Domain crates (`fiat`, `nft`, `prices`, `swapper`, chain crates, …) hold pure rules and stateless third-party provider clients. They take and return `primitives` types and receive config values as parameters.
- Infra crates (`storage`, `cacher`, `streamer`, `search_index`, `pusher`) reach Postgres, Redis, RabbitMQ, Meilisearch and Gorush with `primitives` in and out and no business rules. Only `services` depends on them.
- Consuming is transport and stays in the apps: RabbitMQ queues in daemon consumers (`streamer` readers and `run_consumer`, the one infra dependency the daemon keeps) and the api websocket's Redis pub/sub subscription. The consumer passed to `run_consumer` and all publishing come from `services`.
- Consumers receive narrow traits for the provider and infrastructure operations they use. Concrete adapters stay in the composition root; do not add a generic forwarding port that merely mirrors an infrastructure client.
- A use case that rejects requests for business reasons returns a typed service error ([`FiatServiceError`](../crates/services/src/fiat/error.rs), [`RewardsServiceError`](../crates/services/src/rewards/error.rs)); the API maps each variant explicitly. The boxed `ApiError` fallback only maps storage, cache and upstream failures.

`just check-boundaries` enforces these dependencies and the repository rules below.

## Repository Pattern

**Storage.** PostgreSQL adapters reach the database through `Database::run(|client| …)`, or `Database::transaction(|client| …)` when several writes must commit together. The closure is sync and runs on a blocking thread with one pooled connection, so put the queries of one unit of work in one closure and finish network calls before opening it. Storage-level repository traits are implemented on `DatabaseClient` and take and return `primitives` types; row models (converted with `as_primitive()`), `sql_types` wrappers and `schema` stay `pub(crate)` to `storage`. When no primitive fits (surrogate ids, partial projections), return a small plain struct from the repository module (`DeviceRecord`, `PriceAsset`). Resolve surrogate keys inside storage.

**Services.** A service receives an async repository port for the operations it uses, never `Database` or `DatabaseClient`. Each domain module has one `repository::Repository` port and its PostgreSQL adapter, in `repository.rs` or a `repository/` module; extend it only for operations with current consumers rather than making a forwarding trait per service. Only these adapters and `backend.rs`, which owns the pool, touch `Database`, `DatabaseClient` or storage-level repository traits. Each domain module wires itself in its `services.rs`, from its one repository builder; `backend.rs` keeps only what every domain shares, and a call site never constructs an adapter.

**Keep rules out of queries.** No function outside `storage` takes a `DatabaseClient`: a helper that takes it hides queries behind its name and ties its rule to Postgres. Queries that always go together become one storage-level repository method. A decision (a time window, a fallback, a validation) is a pure domain or service function over what the closure read. When a unit only reads, the adapter returns the facts and the service decides; when it interleaves reads, a rule and a write, the adapter keeps the unit in one closure and calls the rule from domain or service code.

**Names.** Storage repositories and service ports name every method with one of five verbs: `get_` reads (a count, a sum or a yes or no too), `add_` inserts, `set_` inserts or replaces a value or a set, `update_` changes fields and always takes `(filters: Vec<XFilter>, updates: Vec<XUpdate>)`, and `delete_` removes; a domain action is named by what it writes (`add_redemption`, `update_referral_verified`). One method serves each operation: an id is a filter (`AssetFilter::Ids`), so there is no id-based twin of a `_by_filter` method and no per-column method; when a call needs a new condition, add a variant to the repository's filter enum, which implements `QueryFilter` so reads and updates share one condition.

**Writes of several rows.** Many processes write the same tables at once, so:

- **One method writes a row.** A row calculated from others, such as an hourly chart average, is written in the transaction that writes its source and never again by a job.
- **Write rows in one order.** Put the rows through `in_key_order` before the insert, upsert or loop. Two writers that lock the same rows in different orders deadlock, and Postgres cancels one of them.
- **Write only changed rows.** A write that often repeats what is stored skips those rows itself, with `.filter(column.ne(excluded(column)))`, or `is_distinct_from` for a nullable column. A row with a version, such as `last_updated_at`, compares only that. Take the changed rows from `.returning(…)` for the next step. Callers do not read first to check: the row can change in between.

References: [`PricesRepository`](../crates/storage/src/repositories/prices_repository.rs) for storage; for a service, the assets [`Repository`](../crates/services/src/assets/repository.rs) port and adapter, [`AssetRankUpdater`](../crates/services/src/assets/asset_rank_updater.rs), which holds only the port and is tested through the shared [`MemoryAssetRepository`](../crates/services/src/testkit/asset_repository.rs), and their [wiring](../crates/services/src/assets/services.rs).
