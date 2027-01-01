# Setup

Use when preparing a machine or a fresh checkout for iOS work.

## Prerequisites

macOS on Apple Silicon (Gemstone does not build on Intel Macs), the latest stable Xcode, `just`, and Homebrew.

## Initial Setup

From the repo root:

```bash
just setup-git                  # the GRDB submodule
just core install-rust
just ios install                # iOS Rust targets, SwiftFormat, xcbeautify, and the generated Gemstone sources and library
just ios spm-resolve
```

Run them before opening a fresh checkout in Xcode: SwiftPM cannot resolve the packages until the Gemstone sources exist. The root `just install` installs the shared tools once and then both platforms' dependencies; `just ios install` assumes the shared tools are already there.

Then `just generate-stone` and `just run-ios` from the repo root is the everyday flow; [Core Integration](core-integration.md) explains what is generated.

Apple framework documentation ships inside Xcode at `/Applications/Xcode.app/Contents/PlugIns/IDEIntelligenceChat.framework/Versions/A/Resources/AdditionalDocumentation`.
