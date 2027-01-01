# Tests

Use when writing or changing any Core test or fixture. Live and database tests are in [Integration Tests](integration-tests.md).

## Conventions

- `#[tokio::test]` for async, `Result<(), Box<dyn std::error::Error + Send + Sync>>` for test errors, and `.unwrap()` rather than `.expect("...")`; the test name already says what failed
- One test function per behavior with as many assertions as it needs, named `test_<function_name>`
- Compare whole values with `assert_eq!` against a constructed expected value (derive `PartialEq` on test-relevant types). Do not destructure with `let ... else { panic!() }`, and do not `assert!(x.contains(...))`

## What to Test

- Follow the shared [test-intent rule](../../skills/engineering-principles.md#tests). Exact bytes or serialized output belong in tests when they are the contract: signing vectors, request encoding, and compatibility fixtures
- Do not unit-test static lookup tables, fixture catalogs, enum-to-variant wiring, or literal configuration by copying their values into assertions. Test the behavior that consumes the data, an invariant shared across entries, or a validation boundary; with no independent behavior, add no test
- Client and request tests follow [Architecture § 12](../../docs/ARCHITECTURE.md#12-a-clients-requests-are-one-enum-the-client-only-sends)

## Test Data

A response body a test feeds in (Gem API, RPC, WebSocket), and any other JSON longer than about 20 lines, lives in the owning crate's `testdata/` and loads with `include_str!`, never as an inline string const; never embed request, response, or transaction JSON with `serde_json::json!` in test files. Only a body built with `format!` from test values, or a one-line stub of a field or two such as `{"balance":"1000"}`, stays at the call site. A file read in one place is `include_str!` at that call; a `const` holds it only when it is read in several places.

A live response saved as a fixture keeps only the fields the model deserializes (required ones included) and the code reads, with their real values; drop logs, rewards, headers and other unread fields, even when sibling fixtures keep the raw response. Rerun the tests to prove the trimmed file still decodes and maps the same.

## Testkit Mocks

A mock exists once, beside its type, so every test reuses it instead of rebuilding the value.

- A test takes a value, a double, or the unit under test from a mock in the testkit of the crate or gemstone folder that defines the type: `impl Type { pub fn mock() -> Self }`, plus `mock_<shape>()` or `mock_with_<field>(..)` for shapes current tests use. A foreign type gets a free `mock_<type>()` in the consuming crate's testkit. Defaults are the usual case; parameterize only what current tests vary and set a one-off field at the call site with `Type { field, ..Type::mock() }`.
- A test module defines no fixture of its own: no `fn document()`, `fn tag(..)`, `fn service()`, `sample_*`, `create_*` or `make_*` helper, and no closure that assembles a value, even for one test. Search the owning testkit first and extend an existing mock rather than adding a near-duplicate; merge near-duplicate mocks into one with sensible defaults and delete mocks nothing calls.
- A store or port double records every write it accepts and answers reads from what it recorded. A method that takes a write and returns `Ok(())` without keeping it makes "the row was saved" pass whether or not the code saved anything.
- The test keeps literal inputs, `testdata/` payloads, direct calls to the real constructor, helpers that assert or decode rather than construct, and a double that probes one test's behavior (counts writes, delays a read).
- Share a fixture only when its domain meaning is shared. Identical address or payload literals used for different provider roles are not automatically the same fixture. Keep provider-specific wallet or identity fixtures in that provider's testkit, give constants a `TEST_` prefix, and gate live-test-only fixtures with the same feature as their consumers.

**Layout.** `src/testkit/mod.rs` with one `<type>_mock.rs` per type, or `src/testkit.rs` for a few mocks, declared `#[cfg(any(test, debug_assertions))] pub mod testkit;`. Debug builds compile every testkit and release builds leave them out, so nothing that ships carries a mock. Never add a `testkit` feature: a feature that tests turn on makes `cargo build` and `cargo test` each rebuild the crate and everything above it. Binary apps declare `#[cfg(test)] mod testkit;`; a gemstone folder uses `#[cfg(test)] pub(crate) mod testkit;`, with store and port doubles named after the trait (`MemoryPreferencesStore`) and cross-cutting doubles in `gemstone/src/testkit.rs`.

**Across crates.** Consume another crate's mocks through a plain dependency on it, listed under `[dev-dependencies]` only when it is not already a dependency; never re-create a local copy. Only tests call a mock: production code that reaches a testkit compiles in debug and fails `just lint`. Use a testkit only across a boundary the consumer's own code owns: `api` reaches data through clients and never uses `storage::testkit`. A test that has to fake another layer's rows is testing at the wrong layer or repeating that layer's test; move or delete it.

Reference: `crates/primitives/src/testkit/asset_mock.rs`, `crates/storage/src/testkit/tag_mock.rs`, `crates/search_index/src/testkit/asset_list_mock.rs`, `crates/gem_hypercore/src/testkit.rs`.

## Contract Return Data and Signer Vectors

Build mocked `eth_call` return data with the generated contract bindings (`<Contract>::<method>Call::abi_encode_returns(...)`, see the `gem_tempo` fee calculator tests) instead of hand-rolled hex. Signer tests assert the byte-exact signed transaction hex (see `gem_evm/src/signer/chain_signer.rs`); do not add decoder helpers to re-derive fields a vector already pins.
