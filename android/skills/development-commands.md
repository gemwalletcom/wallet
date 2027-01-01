# Development Commands

Use the `just` recipes for the common workflows and Gradle tasks for one module. Run both from `android/`, or prefix a recipe with `just android` from the repo root. Release builds are in [Release](release-and-verification.md).

## Build and Run

```bash
just build                  # debug APK of the google channel
just start-emulator         # create and boot the emulator; stop-emulator shuts it down
just run                    # build, install and launch on the emulator, then stream its log
just run-device             # the same on a connected phone
just clean
```

From the repo root, `just start-emulator`, then `just run-android` is the everyday flow.

For presentation-only Compose work, build the owning module instead of the app:

```bash
./gradlew :features:assets:presents:assembleDebug
./gradlew :ui:assembleDebug
```

Use `just build` when the change touches app composition, navigation wiring, flavor-specific code, generated bindings, or code that cannot be validated by a module build.

## Test and Lint

```bash
./gradlew :features:assets:viewmodels:testDebugUnitTest   # one library module while iterating
./gradlew :app:testGoogleDebugUnitTest                    # the app module only
just test                                                 # every module's unit tests, before a commit
just test-integration                                     # tests in integration packages, on Robolectric
just build-test                                           # compile the device tests
./gradlew :app:connectedGoogleDebugAndroidTest            # the app's device tests on a running emulator
just lint                                                 # Android lint
```

Run the narrowest relevant task while iterating, then finish with the appropriate broader validation. `just test` uses `--continue`, so one run reports every failing module. `./gradlew testGoogleDebugUnitTest` on its own runs the app module only: library modules have no flavored test task, so their tests are silently skipped and the build still succeeds.

Every Gradle test task builds the host Core library first and takes it as an input, so a native-only change reruns the tests and an unchanged library keeps previous results.

## Dependency Lock

```bash
just lock
just lock-check
```

`app/gradle.lockfile` pins every version `:app` resolves, which includes everything the library modules ship, and `buildscript-gradle.lockfile` pins the build plugins. A build that resolves a version outside the lock fails, as does a configuration the lock does not list. After changing a dependency, a plugin or a build variant, run `just lock` and commit both files with the change; `just lock-check` regenerates both files and fails when they differ from the committed ones. Library modules keep no lockfile of their own.

## Core Changes

The Gradle build regenerates the Kotlin bindings and the native libraries on its own whenever Core sources change, so there is no separate generation step for app builds. Generated models are separate: run `just generate-models`.

A local debug build compiles Core for `arm64-v8a` only, which covers the Apple Silicon emulator and current devices; a release build compiles the ABIs its channel lists in `gradle/channels.gradle.kts`. Set `GEMSTONE_ANDROID_ABIS` (for example `GEMSTONE_ANDROID_ABIS=arm64-v8a,armeabi-v7a`) to install a debug build on a 32-bit device.

`just localize` regenerates the string resources ([Localization](../../skills/localization.md)).
