# Integration Tests

Use when adding, changing, or running a live network test or a Postgres-backed test.

- Test deterministic behavior with fixtures or injected clients. Add a gated live test for RPC and provider functionality to verify real network compatibility
- Put every live test in a module named after its feature (`#[cfg(all(test, feature = "chain_integration_tests"))] mod chain_integration_tests`, `swap_integration_tests` for swap providers), never a gated `mod tests` or a gated test fn inside one: unit test runs skip only names containing `integration_tests`, and `just test-integration` selects by the feature name. A test target under `tests/` sets `test = false` and `required-features`, so it runs only on demand
- Gate Postgres-backed tests behind `database_integration_tests`. `Database::mock()` (storage testkit) connects to `DATABASE_URL` through one connection held in a test transaction, so every write rolls back when the pool drops; migrate first (`just migrate`), then run `just test-database`
- Live tests assert stable invariants, never a tolerance against live network values or values recomputed from separate calls; exact numeric behavior belongs in unit tests with deterministic inputs
- Verify both successful calls and error propagation, with recent blocks for batch operations and realistic contract addresses for `eth_call`
- Treat `--no-run` as compilation coverage only. Confirm that the intended live test actually ran before reporting provider compatibility
