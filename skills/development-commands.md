# Development Commands

Use the root `justfile` to drive common repo workflows.

## Common Commands

```bash
just                    # list all commands
just install            # install shared tools, then iOS and Android dependencies
just setup-git          # initialize the iOS submodules
just build              # build both apps
just test               # unit tests of both apps
just test-integration   # integration tests of both apps
just lint               # lint both apps
just clean              # clean iOS, Android, and Rust build caches
just generate           # regenerate models + bindings for both platforms
just localize           # update localization for both platforms
just run-ios            # build, install, and run iOS
just start-emulator     # start the Android emulator
just run-android        # build, install, and run Android
just maestro-smoke ios  # run the Maestro smoke suite, or android
```

[Quality Checks](quality-checks.md#closing-matrix) says when to run the `check-*` recipes, and [Release Process](release-process.md#versioning) covers `just bump`.

## Platform Entry Points

`just ios <recipe>`, `just android <recipe>`, and `just core <recipe>` run a platform's own recipe from the root, for example `just ios build`; the recipe name alone works inside that folder. `just --list <platform>` lists them.

Load the platform guide before dropping into platform-specific commands or tooling details.
