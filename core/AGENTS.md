# AGENTS.md

Guidance for AI assistants (Claude Code, Gemini, Codex, etc.) collaborating on this repository.

## Skills

Read this file first, then load the relevant skills for your current task. `project-structure.md`, `development-commands.md`, `code-style.md`, `tests.md`, and `defensive-programming.md` are the default set for most Core work. Load `setup.md` for environment or bootstrap work, `error-handling.md` when touching error surfaces or JSON access, `architecture.md` when changing provider/repository/UniFFI patterns, `common-issues.md` when debugging tricky failures, `swapper-checklist.md` only for swapper integrations, `new-chain-checklist.md` when adding or restructuring a chain, and `localization.md` when adding Core user-facing strings.

- [Project Structure](skills/project-structure.md) — Repo layout, crates, and tech stack
- [Setup](skills/setup.md) — Toolchain, backend prerequisites, and the mbx build cache
- [Development Commands](skills/development-commands.md) — Build, test, lint, format, mobile
- [Code Style](skills/code-style.md) — Formatting, naming, imports, code organization
- [Error Handling](skills/error-handling.md) — Error types, propagation, JSON access
- [Architecture](skills/architecture.md) — Provider/mapper, repository, RPC, UniFFI patterns
- [Tests](skills/tests.md) — Test conventions, mocks, integration tests
- [Defensive Programming](skills/defensive-programming.md) — Safety rules and exhaustive patterns
- [Common Issues](skills/common-issues.md) — Known anti-patterns and their fixes
- [Swapper Checklist](skills/swapper-checklist.md) — Integration checklist for swapper providers
- [New Chain Checklist](skills/new-chain-checklist.md) — Boundary rule, factory dispatch, and steps for adding a chain
- [Localization](skills/localization.md) — Fluent strings in the `localizer` crate and typed accessors

## Design Docs

Subsystem references live in [docs/](../docs). Read the relevant one before changing that area:

- [Gem Keystore v4](../docs/KEYSTORE_V4.md) — keystore file format, v3 migration, account public keys, and the keystore-internal signing / device-auth contract (key never crosses the FFI boundary)
- [Device](../docs/DEVICE.md) — Ed25519 request signing, device registration and subscriptions, the WebSocket stream, and wallet authentication
- [Core Features and Providers](../docs/FEATURES.md) — chain capabilities and indexing, WalletConnect, swap, fiat, and NFT provider coverage
- [Post-quantum accounts](../docs/POST_QUANTUM.md) — the account upgrade flow, the NEAR ML-DSA key derivation, and each network's post-quantum scheme, upgrade path and launch

## Before Coding

- Follow [Code Style § Imports](skills/code-style.md#imports), including the Diesel DSL exception
- State assumptions explicitly. UniFFI bounds, lifetimes, provider trait contracts, and JSON shape assumptions are invisible — call them out so a reviewer can spot the wrong one
- Ground changes in the owner, callers, and relevant example using [Task Workflow](../skills/task-workflow.md#2-ground-the-change-before-editing)
- When working with multiple providers, follow [Provider and Mapper](skills/architecture.md#provider-and-mapper) and compare sibling implementations before editing. Use fiat providers, price providers, and chain providers as the structural references.
- Resolve conflicting patterns with the shared [Engineering Principles](../skills/engineering-principles.md#clean-code-principles)
- Fuzz only the critical parsers, where a wrong decode of outside input can lose funds or keys: transactions to sign, payment links, WalletConnect payloads, sign messages, addresses, keystore files and private keys. A new parser of that kind gets a target in `fuzz/`, and a change to one runs `just fuzz` before merge. Code that only passes input to a parser that already has a target, or checks something its types already guarantee, gets unit tests instead. A target that decodes and re-encodes asserts the round trip, so a wrong decode fails as loudly as a panic
- Use single-word names for Core settings fields and YAML keys; `_` is reserved for separating the settings hierarchy in environment variables
- Keep `docs/FEATURES.md` (repo root) focused on supported chains, providers, and public capabilities. Update it only when that coverage changes. Small config changes, internal flags, bug fixes, and refactors do not need documentation unless the user asks. Keep required updates brief; do not add implementation or deployment walkthroughs. Recheck dynamic provider coverage weekly; update the reviewed date only after rechecking the linked provider sources

## Task Completion

Follow [Task Workflow](../skills/task-workflow.md#4-verify-the-actual-result) and the Core rows in [Quality Checks](../skills/quality-checks.md); Cargo feature and CI lint details live in [Development Commands](skills/development-commands.md#code-quality). Apply [Cross-Platform Awareness](../skills/cross-platform-awareness.md) for mobile integration changes. Read [Tests](skills/tests.md) before writing or changing any test.
