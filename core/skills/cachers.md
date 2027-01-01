# Cachers

Use when adding or changing anything stored in Redis.

Redis is reached through cachers in the `cacher` crate, one `src/cachers/<name>.rs` per contract: a `…Cacher` trait with the async operations its consumers use and its `impl` on `CacherClient`. A cacher takes and returns `primitives` types, or a small plain struct from its module when none fits (`CachedFiatQuote`, `SafeScanTarget`). Keys, TTLs, serialization and pub/sub channels stay inside the crate. A cacher is already a narrow async port, so a service receives `Arc<dyn …Cacher>` from the composition root directly; decisions such as generated ids, defaults and what a missing entry means stay in the service. `Store` names persistence ports, not caches.

For cache-or-get operations, reuse [`get_or_set_with_fallback`](../crates/cacher/src/cache.rs): it returns a fresh value, requests a replacement when the value is stale or missing, and returns the previous value when the refresh fails. The duration passed in controls freshness; the key's much longer Redis TTL controls retention. A failed refresh never rewrites the previous value or extends its freshness. A stored value in an older shape reads as missing and the next refresh replaces it, so a schema change keeps its key.

The website's fee estimates have one writer, the transactions worker's per-chain job; the `/chain/fee-estimates` routes only read what it stored and never call nodes.
