# Task Workflow

Use for every task. Follow the requested scope, ground changes in existing code, and verify the result. Do not hard-wrap prose in docs, skills, commit messages, or PR bodies: keep one paragraph per block and one list item per line, leaving code, tables, and headings intact.

## 1. Establish the Task Contract

- Classify the request: investigate, review, implement, or publish. Investigation and review stay read-only unless fixes are requested. Publication follows [Commits and Pull Requests](commits-and-pull-requests.md#publication-boundaries); prior session authorization stays valid.
- Confirm repository, workspace, revision, and working-copy status. Preserve unrelated changes.
- Fetch remote state only when needed. Record exact base/head for reviews; compare PRs against their own bases (`git range-diff` when bases differ) and inventory review threads separately.
- Load applicable platform guides and topic sections once via the [architecture index](../docs/ARCHITECTURE.md#find-the-relevant-contract-and-example). State assumptions affecting scope, security, or compatibility.
- Before changing behavior, read the area's [Product](../docs/PRODUCT.md) page and raise any rule change with the user first. Record durable user-facing rules there in the same change, omitting release notes, minimum versions, or implementation details.

## 2. Ground the Change Before Editing

- Read the entry point, owner, callers, analogue, and tests/testkit; check analogues against current contracts before reuse.
- For behavior changes, post a brief progress update naming the intended change, owner, reference, and checks.
- Trace input through the domain rule to its consumer; declarations, generated models, and registrations alone do not prove behavior.
- Justify any new type, helper, service, module, or dependency against the existing owner per [Engineering Principles](engineering-principles.md#abstractions-must-earn-their-place).
- For large refactors or audits, freeze the starting point, affected surfaces, and review range. Keep observed behavior, proposals, and upstream compatibility claims distinct.

## 3. Run a Tight Implementation Loop

- Change the owner, then consumers: Core and tests → generation when required → apps. Apply [Cross-Platform Awareness](cross-platform-awareness.md).
- Use narrow checks from [Quality Checks](quality-checks.md) while iterating. Preserve working checkpoints at Core → bindings → app boundaries.
- Delegate bounded independent searches or verbose verification when useful; the implementing agent still reads the affected owner and callers.
- When a design is rejected, re-examine ownership and remove that path before replacing it. Resolve failures from evidence, not stacked workarounds.
- Keep output focused. After compaction, recover scope, changes, decisions, and checks from the checkpoint and diff; reread guidance only if missing, changed, or newly relevant.
- **Cleanup round one**, before the closing verification batch: review the whole diff for unnecessary abstractions, duplicate paths, dead code, stale fixtures, imports, and inconsistent naming. Every new symbol needs a current consumer or contract. Keep cleanup within the task.

## 4. Verify the Actual Result

- Run applicable [Quality Checks](quality-checks.md), including the [Security checklist](security.md#review-checklist) for wallet-critical changes.
- After switching branches with changed generated contracts, check stale ignored artifacts before diagnosing app code; regenerate affected outputs and repeat the focused check.
- Passing checks are not done: prove the result for each change kind with [Proof of Done](quality-checks.md#proof-of-done), which also covers missing setup.

## 5. Hand Off a Reproducible State

- **Cleanup round two**, after verification: read each hunk as a reviewer. Remove remaining redundancy, unused API, prohibited comments, and debugging leftovers. Rerun affected checks if source changes.
- Inspect final diff and status. Report changes, exact commands/results, proof, missing proof and why, skipped or blocked checks, and risks. For wallet-critical flows, surface skipped records, swallowed errors, and untested branches.
- Leave changes uncommitted and external systems unchanged unless the user authorized those actions.
- Local checks are the gate, not CI. Push only after every applicable local check passes, then start the next task while CI runs. Name the checks only CI can run in the handoff, and treat a CI failure as a finding for the next commit.
- A PR body fills in [the PR template](../.github/pull_request_template.md), as [Commits](commits-and-pull-requests.md#commits) says.

## 6. Maintain Agent Guidance

- At handoff, evaluate corrections and costly discoveries. Fix demonstrably wrong guidance during implementation or authorized guidance work; investigations and reviews stay read-only. Otherwise propose the lesson's home. Memory aids retrieval, not policy.
- Keep procedures in `skills/`, platform rules beside the platform, current contracts in `docs/`, and rationale in [Architecture](../docs/ARCHITECTURE.md) (§13 for shapes tried and reverted, §14 for repo-wide choices). Never retain temporary paths, credentials, transient status, or unverified workarounds.
- Use [Guidance Refresh](../.agents/skills/guidance-refresh/SKILL.md) for periodic history sweeps. Verify guidance changes with the documentation checks in [Quality Checks](quality-checks.md).
