# AGENTS.md

Guidance for Coding Agents (Claude Code, Codex, Gemini, etc.) collaborating in this monorepo. This file is the routing layer plus non-negotiable rules; everything else lives in a skill, platform guide, or design doc—load only what the task needs.

## Using the Guidance

The user's task defines scope and authorization. Shared rules apply to every agent; platform guides specialize them without contradicting them. Current subsystem contracts govern design; nearby code provides examples, not permission to copy a violation. Agent memory and external skills are advisory and must be checked against these sources. When guidance disagrees, resolve it from the current contract and source, fix the stale rule, and ask only when a product or security decision remains unresolved.

## Skills

`task-workflow.md`, `cross-platform-awareness.md`, and `engineering-principles.md` apply to every task. The rest are load-on-demand; the one-line description tells you when.

- [Task Workflow](skills/task-workflow.md) — Scope, investigation, cross-stack order (Core → bindings → iOS/Android), verification, cleanup rounds, handoff, and guide maintenance
- [Cross-Platform Awareness](skills/cross-platform-awareness.md) — Rules for changes that can affect both apps
- [Engineering Principles](skills/engineering-principles.md) — Ownership, reuse, minimal abstractions, and test intent
- [Project Overview](skills/project-overview.md) — Repo layout, layer architecture, and ownership boundaries
- [Development Commands](skills/development-commands.md) — Root build, generate, localization, and platform entrypoint commands
- [Quality Checks](skills/quality-checks.md) — Iteration and closing check matrices per change type
- [Code Review](skills/code-review.md) — Review checklist for correctness, conventions, parity, and adversarial security hardening
- [Security](skills/security.md) — Wallet-critical security rules for key material, signing, auth, and transaction handling
- [Localization](skills/localization.md) — Fluent sources, generation, and generated output locations for both apps
- [Translation Review](.agents/skills/translation-review/SKILL.md) — Context, approved terminology, compact labels, and scheduled localization audits
- [Maestro UI Testing](skills/testing-maestro.md) — When to use Maestro flows vs unit or native UI tests, and cross-platform authoring rules
- [Commits and Pull Requests](skills/commits-and-pull-requests.md) — Commit messages, PR titles and bodies, and which publish actions a request covers
- [Release Process](skills/release-process.md) — Branching, versioning, store builds, and removing or disabling support
- [Guidance Refresh](.agents/skills/guidance-refresh/SKILL.md) — How lessons become shared guidance, budgets, skill format, and the local sweep each teammate runs

## Platform Guides

Read the relevant platform guide(s) before editing code in that area:

- [iOS](ios/AGENTS.md) — SwiftUI, MVVM, SPM modules, testing conventions
- [Android](android/AGENTS.md) — Kotlin, Compose, Hilt, Gradle workflow
- [Core](core/AGENTS.md) — Rust crates, UniFFI, generated models, clippy, defensive programming

Read every affected guide when a task spans platforms. Generation and parity requirements live in [Cross-Platform Awareness](skills/cross-platform-awareness.md); verification commands live in [Quality Checks](skills/quality-checks.md).

## Design Docs

Cross-platform subsystem references live in [docs/](docs). Read the relevant one before changing that area:

- [Product](docs/PRODUCT.md) — User-facing rules and their reasons, failure behavior, platform differences, and open decisions, organized by area under [docs/product/](docs/product)
- [Architecture](docs/ARCHITECTURE.md) — Ownership contracts, worked examples, and the screen-service map
- [Open work](docs/TODO.md) — Every open item, ordered, with the exemplar to copy for each; delete an item's line in the commit that lands it
- [Performance](docs/PERFORMANCE.md) — responsiveness principles, budgets, and testing for wallet, asset, transaction, confirmation, and swap screens on both apps
- [Deep links](docs/DEEPLINKS.md) — deep link URL contract, support-chat links, and the web association requirements
- [App lock and authentication](docs/AUTH.md) — every prompt result on iOS and Android
- [Device](docs/DEVICE.md) — device authentication, registration and subscription sync, and the WebSocket stream
- [WalletConnect Pay](docs/WALLETCONNECT_PAY.md) — payment links: gateway protocol, actions, identity verification, on-chain settlement, activity record and tracking
- [Dynode](docs/DYNODE.md) — local proxy usage and configuration
- [Lightning](docs/LIGHTNING.md) — Spark
- [Parser](docs/PARSER.md) — `parser_state` settings and when the parser checks for new blocks

Core-owned subsystems (keystore, device and wallet authentication, WebSockets, provider coverage) are listed in [core/AGENTS.md](core/AGENTS.md).

## Security

This is a crypto wallet. Treat security-sensitive changes as high risk by default.

- Read [skills/security.md](skills/security.md) before changing key management, wallet import/export, seed phrases, signing, transaction construction, auth, secure storage, or cryptographic flows
- Never log, print, persist, snapshot, or expose secret material unless the feature explicitly requires secure handling and existing patterns already support it
- Preserve transaction integrity: amounts, addresses, chain IDs, signatures, simulation data, and confirmation flows must stay explicit and verifiable
- Prefer existing secure-storage and auth layers over inventing new persistence or authentication paths
- This repository is public, and what is published to it stays readable after it is edited or deleted. Publish only what anyone may read: never secret material, a real user's data, support or internal context, or private infrastructure, in code, fixtures, docs, commits, PRs, comments, issues, images or artifacts

## Task Completion

Follow [Task Workflow](skills/task-workflow.md#4-verify-the-actual-result) for end-to-end verification, both cleanup rounds, and handoff; [Quality Checks](skills/quality-checks.md) defines required commands and [Proof of Done](skills/quality-checks.md#proof-of-done). Review wallet-critical changes with [Security](skills/security.md#review-checklist). A pull request shows an architecture or data-flow change as before and after Mermaid diagrams in its body.
