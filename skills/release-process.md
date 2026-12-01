# Release Process

Use when versioning, tagging, committing for review, rebasing, publishing, or triggering store builds.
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

## Commits

- Run the relevant tests, linters, and formatters before committing
- Stage only task-owned paths or hunks and inspect the staged diff; preserve pre-existing staged changes. Do not use `git add -A` in a shared checkout
- The subject is one short imperative line of at most 72 characters that names the change, not its contents: an optional area prefix (`iOS:`, `Android:`, `Core:`, `Docs:`) and the TODO id in parentheses at the end, as in `Android: swap quotes without a case (MOD320)` or `Generate swap and chart mocks (GEN298)`. What changed in detail, the reason, the behaviour kept and the measured effect go in the body, after a blank line; never join clauses with `;` in the subject
- Do not hard-wrap commit messages; see [Task Workflow](task-workflow.md)
- Do not add agent attribution trailers, `Co-Authored-By` lines, or session links to commits or PR descriptions. The commit body is optional: a sentence or a numbered list of the changes
- For a cross-stack feature, keep dependency-ordered commits that each build on their own (Core, then the Core provider or swap layer, then apps). Do not squash or re-split them without asking; that shape is what makes review and bisect work

## Release Builds

- Store builds check out the release tag, so confirm it exists remotely before starting a build. `release_on_tag.yml` creates the GitHub release with generated notes when the tag is pushed, as a pre-release: internal builds stay pre-releases, and a production release becomes the latest release once its universal APK is attached, which is what the README's APK link and the APK update check read.
- Android: `android/reproducible/docker.sh <channel>...` builds the checked-out commit in a pinned Linux container and returns unsigned files: the Play AAB for `google`, an APK for every other channel (see `android/skills/release-and-verification.md`). The release pipeline signs them; F-Droid rebuilds the `fdroid` channel on its own servers through `android/reproducible/fdroid/`.
- iOS: `just generate-stone` builds the Rust static libraries and UniFFI sources the archive links, then the `Gem` scheme is archived in the Release configuration from `ios/Gem.xcodeproj` with `SWIFT_OPTIMIZATION_LEVEL=-Osize` on the command line. `just archive-release` passes `SWIFT_COMPILATION_MODE=wholemodule` as well, because the size setting alone gave a different executable on a second build machine; the store build has to pass both before it can match a rebuild.
- iOS verification: `ios/reproducible/build.sh` builds the checked-out commit unsigned in a fixed folder, and `ios/reproducible/compare.py` checks the result against a published IPA, or a published IPA against the App Store copy (see [its README](../ios/reproducible/README.md)). A store build matches a rebuild only when it is made the same way: in that folder, with the same Rust path remaps, the same Xcode build and the same Swift settings on the command line. Before a change to anything under `ios/reproducible/` reaches a tag, build one commit twice with the changed scripts and run `compare.py` on the two apps. The `iOS Reproducible Build` workflow runs the same build on a GitHub-hosted Mac for every tag and for a pull request that changes those scripts, and compares the result with the IPA attached to the tag's release when there is one.
- When two releases with near-identical source differ in binary size or behavior, suspect the build machine's Rust toolchain and cargo cache state before source: archive both tags locally on one machine and compare.

## Publication Boundaries

- Treat branch creation or switching, commit, rebase, push, force-push, PR creation, issue creation, review replies, and thread resolution as separate actions; perform only what the user requested.
- `Commit` or `push` applies to the current branch unless the user names another target; branching conventions do not authorize changing it. If no upstream exists or the remote rejects the push, report it and ask instead of inventing a target.
- Follow the requested commit shape. Do not squash or split commits unless requested or required by repository policy.
- Before rebasing, fetch the intended upstream and verify the current branch, worktree, local changes, and target base. Rerun focused verification after resolving conflicts.
- A rebase or amended commit does not authorize a push. When rewritten history must be published, verify the remote branch and use `git push --force-with-lease` rather than an unconditional force push.
- Do not continuously rebase merely because upstream moved. Rebase for a real conflict, an explicit request, or a stated release requirement.
- While a PR is under review, do not amend or force-push per comment. Batch fixes in the working tree until the review round ends, then push one update so reviewers can diff against what they commented on.

## Removing or Disabling Support

Use when deleting or hiding a chain, asset, provider, endpoint, serialized field, generated enum case, or persisted identifier.

- Inventory persisted and serialized values first. Existing wallets, accounts, transactions, preferences, and old app versions may still need to decode or migrate the value.
- Inspect actual callers in the currently supported shipped release tags; current-source compilation is not compatibility proof. State which current and legacy clients remain supported: expected failure in an intentionally unsupported client is a release decision, not automatically a blocker, but its user-visible behavior must be understood and documented.
- Keep the Core enum and wire value when historical data must stay decodable, and remove mobile exposure through the established mechanism (`#[model(skip)]` on a field, or dropping `Model` from a type's derive) only after confirming that requirement.
- Add an explicit one-time migration on every platform that persists the affected data, and run that platform's migration tests. A fresh install or permanent runtime filtering on every launch is not evidence that upgrades are safe.
- Keep similarly named but still-supported chains and assets distinct: check raw identifiers, filenames, token metadata, and migration predicates so cleanup cannot cross the boundary.
