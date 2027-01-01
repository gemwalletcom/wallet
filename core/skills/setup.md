# Setup

Use when preparing a machine for Core work: toolchain, backend prerequisites, and the Rust build cache.

## Initial Setup

With Homebrew and `just` installed, run from `core/`:

```sh
just install-rust               # rustup; the toolchain version comes from the root rust-toolchain.toml
just install-postgres           # PostgreSQL client libraries, for storage and the backend apps
just install-diesel             # Diesel CLI, for migrations
```

`just install` runs the last two and also installs sccache, which local builds do not need. Mobile targets are in [Development Commands](development-commands.md#mobile).

## Build Cache

Local builds use [mbx](https://mr-boxington.jdx.dev/installation) through its Cargo shim; CI uses sccache ([why](../../docs/ARCHITECTURE.md#rust-build-cache-mbx-locally-sccache-in-ci)). mbx shares compiled artifacts across checkouts, manages per-workspace target directories, and prunes build storage.

```sh
cargo +stable install mbx --locked
mbx setup
mbx doctor
mbx stats
```

After setup, open a new shell and verify that `command -v cargo` resolves to the mbx shim before the rustup Cargo executable. Check the shell used by the agent as well as the terminal: zsh, bash, and fish can have different startup configuration. Agents keep using plain Cargo commands through that shim; `mbx check` is an explicit alternative when shell activation is unavailable.

- When migrating to mbx, remove stale local kache or sccache `build.rustc-wrapper` settings and `RUSTC_WRAPPER` overrides, never CI's.
- A worktree's `target` symlink into the mbx cache is expected. The link can remain after mbx prunes its destination; do not replace it with a shared manually configured `CARGO_TARGET_DIR`.
- Inspect configuration with `mbx settings ls` and storage with `mbx stats`. Set a combined budget with `mbx settings set gc.max_total_size <size>`. The budget covers the shared cache and every managed target together, so keep it well above the shared cache size `mbx stats` reports: with no room left, mbx prunes a target right after the build that filled it. Inspect proposed cleanup with `mbx gc --dry-run` before requesting manual collection.
- After upgrading Cargo, verify a cold build, a warm build, and cache reuse in a second checkout. Build scripts and tooling must consume Cargo's reported output paths rather than assume the layout of intermediate artifacts.
