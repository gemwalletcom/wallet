# Troubleshooting

Use when an iOS build, test, package resolution, or generated-code step fails.

Commands run from `ios/`. Build logs live under `build/DerivedData`. When the command line is not enough, use Xcode for interactive debugging.

## Core Changes Not Picked Up

A stale `libgemstone.a` or `Gemstone.swift` shows up as `no exact matches in call` against a changed Core signature, a UniFFI checksum mismatch that fails most test bundles at once, or tests still seeing the old Core behavior. Rebuild the library and bindings, then rerun the check:

```bash
just generate-stone
just test <TARGET>
```

Only if that still fails, clean and rebuild with `just clean` then `just build`.

## Missing Gemstone Library or Sources

If SwiftPM cannot resolve `Gemstone` in a fresh checkout, or the build fails with missing `libgemstone.a` or undefined `ffi_gemstone_*` symbols, run `just install` and build again.

## Test Failures After Model Changes

Regenerate first, then distinguish stale output, a regression, and an intentionally changed contract. Update expectations only when the intended contract requires it:

```bash
just generate-models
just generate-stone
just test
```

## Multiple Simulators Match the Destination

`xcodebuild` fails with "multiple devices matched the request" when several simulators share the default name. Name one that is unique, or add the OS version:

```bash
SIMULATOR_NAME="<name>" SIMULATOR_OS=<version> just build-for-testing
```

## Package Resolution

When package resolution hangs or fails after a branch switch or a submodule update, run `just setup-git` from the repo root if `Submodules/` is missing or out of date, then:

```bash
just spm-resolve
just spm-resolve-all
```

If still stuck, run `just clean`, then `just install`.
