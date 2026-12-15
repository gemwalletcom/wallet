# Reproducible iOS builds

Anyone with a Mac can rebuild a release from its tag and check it against the copy the App Store delivers. Nothing in this folder reads a signing key or any other secret: `build.sh` produces an unsigned app, and signing and uploading happen outside this repository.

## Build

Needs an Apple Silicon Mac with Xcode, `rustup`, `just`, `xcbeautify` and git.

```bash
git submodule update --init
ios/reproducible/build.sh <tag>
```

`build.sh` builds the tag or commit it is given, and the commit that is checked out when it is given none; never the working tree. The script takes only itself and `ios/Release.xcconfig` from the checkout it runs in, so it also builds tags that predate them. Tags up to 2.114.109 predate the Rust path remap in `ios/scripts/generate-stone.sh`: build those with `build.sh` from commit `8cf1bd779b`. It copies the commit's committed files, and every submodule at the commit it records, into `/Users/Shared/gem-wallet-ios-reproducible/checkout` and builds there with an almost empty environment, so local edits, earlier build output and the caller's variables never reach the result. The unsigned app lands in `ios/build/reproducible/Gem.app` and the build folder is removed. One build uses that folder at a time: a second `build.sh` started on the same Mac before the first has finished exits at once and leaves the folder alone.

The recipe builds the way the store build is made, so a rebuild matches the app the App Store delivers and the release itself does not have to change. Four things outside the commit decide the bytes, and the script fixes or reports each:

| Input | Why it matters | How it is fixed |
| --- | --- | --- |
| The folder the build runs in | The Swift compiler writes the length of a source file's path into the executable wherever it checks that a closure did not escape, and the build UUID the linker writes follows the lengths of the paths it records | The build always runs in `/Users/Shared/gem-wallet-ios-reproducible/checkout`, whose path is 50 characters long like the store build's. A folder under `/tmp` does not work: Xcode names some files there by the `/tmp` path and others by `/private/tmp` |
| The number of processor cores | `SWIFT_OPTIMIZATION_LEVEL=-Osize` takes the Swift packages out of whole-module compilation. Xcode then hands the compiler the Mac's core count, and the compiler splits each module's files into that many batches and optimizes within a batch, so a Mac with another core count gives another executable | The store build and the recipe both take `ios/Release.xcconfig`, which sets the size setting and `-driver-batch-count 16`, the batches of the 16-core Mac that made the earlier store builds, so every Mac gives that Mac's result |
| The home folder and Rust install | Rust panic messages carry the paths of dependency and standard library sources | Every release build of Core remaps both, the store's and a rebuild's alike: `ios/scripts/rustc-remap-paths.sh` wraps each compiler call and maps the Cargo home to `/cargo` and the standard library sources to the `/rustc/<commit>` path a toolchain without `rust-src` uses. It is a wrapper and not Rust flags because cargo puts Rust flags in the hash of library file names, and a flag that names a home folder would differ between Macs |
| The Xcode build | Another compiler or SDK gives another executable | The script prints the Xcode it uses; the `DTXcodeBuild` key in the published `Info.plist` names the one the release used. Select it with `xcode-select` or `DEVELOPER_DIR` |

The Rust toolchain is the one the root `rust-toolchain.toml` names; `rustup` installs it on first use. `just archive-release` on its own does not take `ios/Release.xcconfig`, so its output is not the store's.

## Compare two builds

```bash
ios/reproducible/compare.py <first.ipa or .app> <second.ipa or .app>
```

`compare.py` takes two apps, each an `.ipa` or an `.app` folder, and compares every file in the app bundle, its contents and whether it is marked executable. It prints a line for each file that is not byte for byte the same and exits with 0 only when none of them is a difference, with 3 when the only differences are `DIFFERENT IMAGES`, and with 1 for any other difference. A file marked executable in one app and not in the other is a difference whatever its contents. It refuses an IPA that holds more than one app or two entries with one name, and any app that holds a symbolic link. A file that is an executable is never accepted under one of the statuses below except the first:

| Status | Meaning |
| --- | --- |
| `same outside the signature` | An executable that matches once the code signature, the size fields that record it and the encryption flag are set aside |
| `signing file` | `_CodeSignature/CodeResources` or `embedded.mobileprovision`, which only a signed app has |
| `same contents` | An `Assets.car` whose renditions, as `assetutil` lists them, are the same. The asset catalog compiler orders the tables of a catalog with icon appearances differently on every run, so the app's own catalog never matches byte for byte. Needs Xcode; without it the file is reported as `DIFFERENT` |
| `same apart from the build machine` | An `Info.plist` that differs only in `BuildMachineOSBuild`, the macOS build of the machine. Values are compared with their types, so `true` and `1` differ |
| `DIFFERENT IMAGES` | An `Assets.car` that lists the same renditions as the other, with other pixels in the ones named. The asset catalog compiler renders the SVG icons while the app builds, and on a busy machine it now and then gives the edge of one icon a colour from another. Which icon, and whether it happens at all, changes from build to build, so this is reported apart from other differences and is still not a match: look at the images named. A `ZZZZPackedAsset` entry is a sheet the compiler packs small images into |
| `DIFFERENT` | Anything else, with the keys of an `Info.plist` that differ. An executable, `Info.plist` or `Assets.car` that cannot be read is a difference too |

## Verify the App Store copy

```bash
ios/reproducible/compare.py --app-store ios/build/reproducible/Gem.app <App Store copy>
```

The App Store copy goes second, as an IPA or an `.app` folder, encrypted as the store delivers it. The first app is the rebuild, or a published IPA. `--app-store` accepts what the store adds or rewrites, each as `App Store file`, and nothing wider:

- Files in `SC_Info/` at the root of the app.
- An `Info.plist` at the root that differs only in `DTAppStoreToolsBuild` and `UISupportedDevices`. Any other key is a difference and is printed.
- An `Assets.car` the store thinned for one device: every rendition it holds is in the published catalog.

The store re-signs the executable and encrypts its code, and a copy as downloaded still has that range encrypted. No decryption is needed to check it: the signature of the store copy keeps a hash of every 4 KB page of the code as it was before encryption. The script hashes the same pages of the first app and compares them with those hashes, and compares everything outside the encrypted range byte for byte. A page that differs makes the executable `DIFFERENT`, with the number of pages.

The script reads those hashes and does not check who signed the copy, so take the App Store copy from the store yourself. When a copy has no such hashes, or both copies are encrypted, the script compares everything else in the executable, reports how many bytes it could not compare, and exits with 2. A decrypted copy is compared in full.

## Build on GitHub

The [iOS Reproducible Build](../../.github/workflows/ios-reproducible.yml) workflow runs `build.sh` on a GitHub-hosted Apple Silicon Mac when it is started by hand with a tag or commit and the Xcode version the release was built with, which `DTXcodeBuild` in the release's `Info.plist` names. A version the hosted Mac does not have stops the run before it builds. It needs no secret, so a fork can run it too.

- The run summary lists the commit, the Xcode, Rust and macOS versions, and the SHA-256 of the `Gem` executable.
- The unsigned app is uploaded as `Gem-unsigned.ipa`, which `compare.py` reads like any other IPA.

## What a match does not cover

- Entitlements and the provisioning profile, which live in the code signature.
- Whatever an IPA holds outside the app bundle, such as `Symbols/`.
- Bytes in an `Assets.car` that `assetutil` does not list.
- File permissions other than the executable one.
- That the signature in an App Store copy is Apple's. The check of the encrypted code relies on the hashes in that signature and does not verify the signature itself.
