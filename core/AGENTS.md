# AGENTS.md

Guidance for Coding Agents working in the Rust core.

## Skills

Read this file first, then load the skills the task needs. Project Structure, Development Commands, Code Style, Tests, and Defensive Programming are the default set for most Core work.

- [Project Structure](skills/project-structure.md) — Which crate or app owns a capability, and where a new crate belongs
- [Development Commands](skills/development-commands.md) — Build, test, lint, dependencies, and bindings
- [Code Style](skills/code-style.md) — Naming, imports, and code organization
- [Defensive Programming](skills/defensive-programming.md) — Safety rules, exhaustive matching, and API request input
- [Tests](skills/tests.md) — Test conventions, fixtures, and mocks; read before writing or changing any test
- [Integration Tests](skills/integration-tests.md) — Live network and Postgres-backed tests
- [Setup](skills/setup.md) — Toolchain, backend prerequisites, and the mbx build cache, for a new machine
- [Error Handling](skills/error-handling.md) — Error types, propagation, and JSON access, when touching an error surface
- [Providers and Bindings](skills/providers-and-bindings.md) — Provider/mapper, RPC client, and UniFFI patterns, when changing any of them
- [Architecture](skills/architecture.md) — Backend layers and the repository pattern, for any `services`, `storage`, API or daemon change
- [Cachers](skills/cachers.md) — What is stored in Redis, and how a cached value refreshes
- [Common Issues](skills/common-issues.md) — Known traps and their fixes, when debugging
- [Swapper Checklist](skills/swapper-checklist.md) — Adding or changing a swap provider
- [New Chain Checklist](skills/new-chain-checklist.md) — Where chain code lives, factory dispatch, and steps for adding or restructuring a chain
- [Localization](skills/localization.md) — User-facing strings Core produces

## Design Docs

Subsystem references live in [docs/](../docs). Read the relevant one before changing that area:

- [Gem Keystore v4](../docs/KEYSTORE_V4.md) — keystore file format, v3 migration, account public keys, and the keystore-internal signing / device-auth contract (key never crosses the FFI boundary)
- [Device](../docs/DEVICE.md) — Ed25519 request signing, device registration and subscriptions, the WebSocket stream, and wallet authentication
- [Core Features and Providers](../docs/FEATURES.md) — what each chain supports, with a page per area under [docs/features/](../docs/features): security, swap, fiat, WalletConnect, transactions, and NFT provider coverage
- [Dynode](../docs/DYNODE.md) — the node and provider proxy; its code map is in [apps/dynode/AGENTS.md](apps/dynode/AGENTS.md)

## Before Coding

- State assumptions explicitly. UniFFI bounds, lifetimes, provider trait contracts, and JSON shape assumptions are invisible — call them out so a reviewer can spot the wrong one
- Fuzz only the critical parsers, where a wrong decode of outside input can lose funds or keys: transactions to sign, payment links, WalletConnect payloads, sign messages, addresses, keystore files and private keys. A new parser of that kind gets a target in `fuzz/`, and a change to one runs `just fuzz` before merge. Code that only passes input to a parser that already has a target, or checks something its types already guarantee, gets unit tests instead. A target that decodes and re-encodes asserts the round trip, so a wrong decode fails as loudly as a panic
- Use single-word names for Core settings fields and YAML keys; `_` is reserved for separating the settings hierarchy in environment variables
- Update `docs/FEATURES.md` and `docs/features/` (repo root) only when a supported chain, provider, or public capability changes, and keep the update brief, without implementation or deployment walkthroughs. Recheck dynamic provider coverage weekly; update the reviewed date only after rechecking the linked provider sources

## Task Completion

Follow [Task Workflow](../skills/task-workflow.md#4-verify-the-actual-result) and the Core rows in [Quality Checks](../skills/quality-checks.md); Cargo feature and CI lint details live in [Development Commands](skills/development-commands.md#code-quality). Apply [Cross-Platform Awareness](../skills/cross-platform-awareness.md) for mobile integration changes.
