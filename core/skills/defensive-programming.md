# Defensive Programming

Use for any production Rust change.
Apply these production rules together with [Security](../../skills/security.md). Avoid repeated checks only after the relevant invariant is established; see [No Over-Defensive Code](../../skills/engineering-principles.md#no-over-defensive-code).

- **Exhaustive `match`, never `matches!`.** `matches!` silently returns `false` for variants added later; an exhaustive `match` makes the compiler point at every site that must decide about the new variant. When a boolean query over an enum is common, expose it as an accessor method on the type.
- **No `#[allow(dead_code)]`.** Delete the code instead.
- **No `todo!()` or `unimplemented!()`.** Implement the case or return a typed error such as `Error::UnsupportedChain(chain)`, so the failure is a `Result`, not a crash.
- **No `println!` in service code.** Use `tracing::info!` / `tracing::error!` with structured fields so logs carry levels, timestamps, and monitoring context.
- **No `.unwrap()` or `.expect()` in production code.** Propagate with `?` and a typed error; convert options with `.ok_or(Error::MissingKey("key"))?`. `.unwrap()` is fine in tests (see [Tests](tests.md)).
- **No fallback that hides a failure.** `unwrap_or(0)`, `unwrap_or_default()`, or an empty collection on fallible or external data masks the bug at its source; return the `Result`.
- **No error variant for a state that cannot occur.** When an earlier layer already established the invariant, a conversion that cannot fail takes the default (`BigInt::to_u64().unwrap_or_default()` on a fee this crate's own preload produced) instead of an invented `ok_or_else(|| Error::invalid_input(...))`. Reserve `Result` for conditions a caller can actually hit: user input, network data, insufficient balance.

## Request Input

Every API endpoint treats its input as hostile and lets through only what a real app sends. Check what released apps send before refusing a value.

- **Path and query values are typed params** from [`params.rs`](../apps/api/src/request/params.rs). Every ID param shares one rule, `identifier`, that allows only the characters real IDs use and no `..`, so a crafted ID never reaches a query or a URL.
- **JSON body fields are typed too.** One with a fixed set of values or a known format is an enum or an ID type, not `String`.
- **A list is bounded by the request size**: `server.request.limit` caps every body, so a list needs no limit of its own. A device sends all its wallets at once, so refusing a long list would leave it unable to sync. An insert that can pass Postgres's limit of 65,535 parameters goes through `insert_in_batches`, and a caller that needs all of it or none runs in `Database::transaction`.
- **An address that is saved, or sent to a node or provider, passes `gem_address` first.** A lookup in our own tables accepts any ID, because validators and contracts are not wallet addresses.
