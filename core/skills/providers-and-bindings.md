# Providers and Bindings

Use when adding or changing a chain, fiat, price or other provider, its mapper, an RPC client, or a UniFFI-exposed type.

## Key Principles

- One crate per blockchain with the unified RPC client pattern; family crates stay chain-agnostic (see [New Chain Checklist](new-chain-checklist.md))
- `BigDecimal` / `BigUint` for financial values, never floats
- Mobile performance matters: batch RPC calls and avoid chatty request sequences

## Provider and Mapper

Keep sibling providers consistent with [fiat providers](../crates/fiat/src/providers/) and [price providers](../crates/prices/src/providers/): one directory per provider, a thin `mod.rs` for module declarations and re-exports, `provider.rs` for the shared trait implementation and orchestration, and `mapper.rs` for pure transformations. A chain crate has one `provider/` directory with its `chain_traits` implementations, each file beside its `*_mapper.rs`. Compare all affected siblings during review so one provider does not accumulate a different layout or contract.

Network calls, response assembly and provider-specific orchestration stay in the client/provider layer. Deterministic response-to-domain transformations and reusable pure calculations go in the mapper or the owning domain type. Mappers are unit-tested with fixtures; providers are covered by gated live tests. Reference: [`balances.rs`](../crates/gem_hypercore/src/provider/balances.rs) and [`balances_mapper.rs`](../crates/gem_hypercore/src/provider/balances_mapper.rs).

Share traits and configuration types at the family level, and reuse existing clients and nested config structs instead of duplicating wrappers or flattened configuration. Add provider-local client, target, model and testkit modules only when needed; never create empty modules or unsupported trait methods to match another provider's file list.

Do not substitute network-wide data for provider-specific policy. A public chain queue, fee, or contract value does not establish a provider's batching, liquidity, minimum, or completion behavior unless that provider contract explicitly derives from it.

## RPC Clients

- Follow [Architecture § 12](../../docs/ARCHITECTURE.md#12-a-clients-requests-are-one-enum-the-client-only-sends) for request targets, client responsibilities, deliberate transport exceptions, and reference implementations
- `gem_jsonrpc::JsonRpcClient` for blockchain RPC; `requests()` for several calls (one is sent plain, more as a batch); errors propagate as `JsonRpcError`
- RPC calls take hex strings directly; avoid double encoding
- `U256` and `BigUint` convert through `u256_to_biguint` and `biguint_to_u256` in [`u256.rs`](../crates/gem_evm/src/u256.rs)
- Never wrap an immutable request client in a shared `Mutex` or hold that client lock across network or database I/O. Use mutexes only for narrowly scoped mutable coordination

## UniFFI

Exposed APIs are `Send + Sync`, without lifetimes, and return typed errors. Ownership, exports and field types follow [Architecture § 6](../../docs/ARCHITECTURE.md#6-where-derived-domain-answers-live).

Wrap an external model with `#[uniffi::remote(Record)]` on its re-export or alias instead of a duplicate struct plus `From` impls. Reference: [`remote_types.rs`](../gemstone/src/gem_swapper/remote_types.rs).

Fallible foreign methods return `Result`; their error type converts unexpected callback errors into a declared variant instead of panicking. App callbacks map known platform errors, such as offline failures, and let UniFFI forward unexpected errors to this fallback. Keep shared errors such as [`AlienError`](../crates/gem_jsonrpc/src/alien.rs) remote and implement `From<uniffi::UnexpectedUniFFICallbackError>` in the owning crate behind an optional UniFFI feature enabled by gemstone. Gemstone-owned errors implement the same fallback directly.

An exported object that keeps state behind a `Mutex` reads it once per call into a local and derives the whole answer from that snapshot. A guard created inside a larger expression, such as one field of a struct literal, lives until the expression ends, so a later field that locks the same mutex again blocks the calling app thread forever.
