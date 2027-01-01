# AGENTS.md

Guidance for Coding Agents working in the Android app.

## Skills

Read this file first, then load the skills the task needs. Development Commands, Project Overview, and Code Style are the default set for most Android work. [Localization](../skills/localization.md) and [Security](../skills/security.md) are shared with iOS.

- [Development Commands](skills/development-commands.md) — Which `just` recipe or Gradle task builds, tests, or generates what, and the dependency lock
- [Project Overview](skills/project-overview.md) — Module layout and distribution channels, when placing a module or looking for an owner
- [Code Style](skills/code-style.md) — Kotlin, Compose, Gradle dependencies, and threading
- [Room](skills/room.md) — Schema, queries, and migrations, when changing the database
- [Testing](skills/testing.md) — Unit, integration (Robolectric) and device tests, and mocks
- [Setup](skills/setup.md) — Prerequisites and bootstrap, for a new machine or checkout
- [Release](skills/release-and-verification.md) — Release builds, channels, and the reproducible builds
- [Troubleshooting](skills/troubleshooting.md) — Recovery from build, test, emulator, or generated-code failures

Read the [Core guide](../core/AGENTS.md) when the task touches `core/`, generated models, JNI bindings, or shared blockchain behavior.

## Task Completion

Follow [Task Workflow](../skills/task-workflow.md#4-verify-the-actual-result) and the Android rows in [Quality Checks](../skills/quality-checks.md). Verify UI and behavioral flow changes end to end on an emulator or device, following [Proof of Done](../skills/quality-checks.md#proof-of-done).
