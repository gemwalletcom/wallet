# Code Style

Use for any Rust change. The shared [Clean Code Principles](../../skills/engineering-principles.md#clean-code-principles) and [Abstractions Must Earn Their Place](../../skills/engineering-principles.md#abstractions-must-earn-their-place) apply here too; this file holds the Rust-specific rules. [`rustfmt.toml`](../rustfmt.toml) sets the formatting.

## Naming

- Files, modules, functions and variables `snake_case`; types `PascalCase`; constants `SCREAMING_SNAKE_CASE`.
- Crate names: `gem_<chain>` for chain crates; `gem_<name>` for core libraries whose bare name is generic or collides with a crates.io crate (`gem_client`, `gem_hash`, `gem_tracing`); the vendor name for third-party API clients (`coingecko`, `alchemy`); the plain domain name for domain crates (`fiat`, `rewards`, `security`), matching its `services` module. The directory name equals the package name.
- Rely on scope instead of repeating the module or crate prefix inside it: `is_spot_swap` inside `gem_hypercore`, not `is_hypercore_spot_swap`.
- Avoid generic `util`, `utils`, or `normalize` names.
- No type suffixes (`_str`, `_int`, `_vec`); the type system already says it.
- Omit redundant local type annotations; keep those required for inference or a meaningful type boundary.
- Keep `value` for variables derived from `input.value`; use `amount` when the external protocol field requires that name.

## Imports

- Every `use` declaration at the top of the file, ordered standard library, external crates, local crate, then `pub use` re-exports.
- Never import inside a function and never write a fully qualified path inline, including in impl targets, bounds, fields, parameters, and return types. Import the type first.
- The one exception is Diesel DSL imports (`use crate::schema::assets::dsl::*`) inside a query function: they are idiomatic Diesel and keep DSL names from colliding at module scope.

## Code Organization

- Declare third-party dependency versions in the workspace manifest using `{ version = "major.minor.patch" }` tables; keep crate-specific features and optional flags at their consumers.
- Break long files into focused modules by responsibility. A multi-file module is a directory with a thin `mod.rs` (or crate `lib.rs`) that only declares submodules and re-exports the public surface.
- Methods hold intrinsic behavior; a pure function without a natural receiver goes in the existing mapper or rules module ([Architecture § 6](../../docs/ARCHITECTURE.md#6-where-derived-domain-answers-live)). Never create a struct or a generic `utils`, `normalizer`, or `codec` module just to house a helper.
- Reuse existing typed enum accessors for repeated extraction; add one only for a current domain operation.
- Resolve an existing `TODO` or `FIXME` only within the task's scope; otherwise leave it and name it in the handoff.
- Remove unused fields, imports, dependencies and exports; never keep one for future use.
- Name a magic number as a constant with a clear meaning. Check `crates/primitives/src/asset_constants.rs` before defining an asset constant.

## Serialization

- Use `primitives::hex` for hex encoding and decoding, never `alloy_primitives::hex`; replace an existing import when you touch its file.
- **Avoid `#[serde(default)]`**: only use it when the field is genuinely optional in the API response.
- **Fields a response may omit are `Option<T>`**: when adding a field to a struct that parses a provider or RPC response, make it `Option<T>` unless the provider documents it as always present. Only the path that needs the field returns an error when it is `None`, never a default; every other path keeps working.
- **Parse JSON text with `serde_json::from_slice`**: in non-test code write `serde_json::from_slice(text.as_bytes())`, not `serde_json::from_str(text)`. The result and errors are identical, but each reader type compiles its own copy of every deserializer it touches, so mixing the two grows the Gemstone binary. Tests may keep `from_str`.
