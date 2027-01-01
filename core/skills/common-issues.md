# Common Issues

Use when a review, a wrong result, or a build failure points at one of these known traps.

## Tron Energy Estimation

`triggerconstantcontract` simulates the call against live state with the real recipient and value, so its `energy_used` already includes the first-time-recipient storage cost and the energy penalty. Estimate through `TriggerConstantContractResponse::get_energy()` in `gem_tron`, whose only addition is surfacing a failed simulation as an error. Never add `energy_penalty` or a static per-recipient activation fee on top; both double-count and roughly double USDT fee estimates.

## New Postgres Enum Value

Add the value to the `CREATE TYPE` in the migration that first declared it (for example `crates/storage/src/migrations/2023-09-05-011115_transactions/up.sql` for `transaction_state`) and the matching variant to its `diesel_enum!` list in `crates/storage/src/sql_types.rs`. Never add a migration containing `ALTER TYPE ... ADD VALUE`. The deployed database is altered separately, so state the exact `ALTER TYPE <type> ADD VALUE '<value>';` in the handoff.
