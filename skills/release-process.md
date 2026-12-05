# Release Process

Use when versioning, tagging, or triggering store builds, and when removing or disabling support. Commit, push and PR rules live in [Commits and Pull Requests](commits-and-pull-requests.md).

## Branching

- `main` is the only long-lived branch: a change reaches it directly or through a short-lived PR branch, whichever it needs
- Store builds are tags that `just bump` cuts from `main`. Never bump another branch: `main`'s next bump would reuse its build numbers, and the stores refuse a build number they already have

## Versioning

- iOS, Android, tags, and Rust workspace packages use `Major.Minor.Patch`, for example `3.0.0`
- Internal build numbers remain separate and must keep increasing on every release
- Bump versions with:
  ```bash
  just bump patch
  just bump minor
  just bump major
  just bump 3.1.2
  ```
- `just bump` commits the version, creates a signed tag, and pushes both atomically. A tag ruleset restricts this to repository admins, so a non-admin's push is rejected as a whole. Hand the bump commit to an admin to push the tag or create the GitHub release at that commit; `release_on_tag.yml` creates the release once the tag lands
- Unrelated staged, unstaged, and untracked changes are preserved and excluded from the bump commit. The four version files (`ios/Gem.xcodeproj/project.xcproj`, `android/app/build.gradle.kts`, `core/Cargo.toml`, and `core/Cargo.lock`) must be clean before bumping.

## Release Builds

- Store builds check out the release tag, so confirm it exists remotely before starting a build. `release_on_tag.yml` creates the GitHub release with generated notes when the tag is pushed, as a pre-release: internal builds stay pre-releases, and a production release becomes the latest release once its universal APK is attached, which is what the README's APK link and the APK update check read.
- Android: `android/reproducible/docker.sh <channel>...` builds the checked-out commit in a pinned Linux container and returns unsigned files: the Play AAB for `google`, an APK for every other channel (see `android/skills/release-and-verification.md`). The release pipeline signs them; F-Droid rebuilds the `fdroid` channel on its own servers through `android/reproducible/fdroid/`.
- iOS: `just generate-stone` builds the Rust static libraries and UniFFI sources the archive links, then the `Gem` scheme is archived in the Release configuration from `ios/Gem.xcodeproj` with `SWIFT_OPTIMIZATION_LEVEL=-Osize` on the command line.
- iOS verification: `ios/reproducible/build.sh <tag>` rebuilds a tag unsigned the way the store build is made, and `ios/reproducible/compare.py` checks the result against a published IPA or against the App Store copy (see [its README](../ios/reproducible/README.md)). The match holds only while the store build keeps what the recipe copies: a checkout folder whose path is 50 characters long, a 16-core Mac, the size setting, no Rust flags, and the Xcode build the recipe is run with. Passing `-driver-batch-count 16` in `OTHER_SWIFT_FLAGS` gives the 16-core result on any Mac. When one of these changes, change `build.sh` or `store.xcconfig` for the same release. Before a change to anything under `ios/reproducible/` reaches a tag, build one commit twice with the changed scripts and run `compare.py` on the two apps. The `iOS Reproducible Build` workflow runs the same build on a GitHub-hosted Mac for every tag and for a pull request that changes those scripts, and compares the result with the IPA attached to the tag's release when there is one.
- When two releases with near-identical source differ in binary size or behavior, suspect the build machine's Rust toolchain and cargo cache state before source: archive both tags locally on one machine and compare.

## Removing or Disabling Support

Use when deleting or hiding a chain, asset, provider, endpoint, serialized field, generated enum case, or persisted identifier.

- Inventory persisted and serialized values first. Existing wallets, accounts, transactions, preferences, and old app versions may still need to decode or migrate the value.
- Inspect actual callers in the currently supported shipped release tags; current-source compilation is not compatibility proof. State which current and legacy clients remain supported: expected failure in an intentionally unsupported client is a release decision, not automatically a blocker, but its user-visible behavior must be understood and documented.
- Keep the Core enum and wire value when historical data must stay decodable, and remove mobile exposure through the established mechanism (`#[model(skip)]` on a field, or dropping `Model` from a type's derive) only after confirming that requirement.
- Add an explicit one-time migration on every platform that persists the affected data, and run that platform's migration tests. A fresh install or permanent runtime filtering on every launch is not evidence that upgrades are safe.
- Keep similarly named but still-supported chains and assets distinct: check raw identifiers, filenames, token metadata, and migration predicates so cleanup cannot cross the boundary.
