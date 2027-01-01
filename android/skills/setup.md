# Setup

Use when preparing a machine or a fresh checkout for Android work.

## Prerequisites

`just`, and Homebrew on macOS for JDK 17 and the Android SDK command-line tools. Android Studio is optional for building; its SDK at `~/Library/Android/sdk` is the default `ANDROID_HOME`.

## Initial Setup

From the repo root:

```bash
just core install-rust
just android install
```

`just android install` installs Temurin JDK 17, the Android Rust targets, cargo-ndk, the NDK and ktlint. When the SDK at `ANDROID_HOME` has no `sdkmanager`, it installs the `android-commandlinetools` cask, accepts the SDK licenses, and installs the command-line tools into that SDK first, so a machine needs no Android Studio step. The JDK installer can require a password prompt; `just android install-java` runs that step separately and verifies Java.

The root `just install` installs the shared tools once and then both platforms' dependencies; `just android install` assumes the shared tools are already there.

Then `just start-emulator` and `just run-android` from the repo root is the everyday flow.

`local.properties` is local machine configuration and must not be committed.
