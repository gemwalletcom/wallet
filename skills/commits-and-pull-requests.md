# Commits and Pull Requests

Use when committing, writing a PR title or body, rebasing, pushing, or acting on a PR.

## Commits

- Run the relevant tests, linters, and formatters before committing
- Stage only task-owned paths or hunks and inspect the staged diff; preserve pre-existing staged changes. Do not use `git add -A` in a shared checkout
- The subject, which is also the PR title, is one imperative line of at most 72 characters: an optional area prefix (`iOS:`, `Android:`, `Core:`, `Docs:`), then the part that changed, in a word or two a teammate would use, then what a user no longer sees or can now do. Name both halves: the mechanism alone does not say what went wrong for anyone, and the symptom alone does not say what was fixed: `iOS: Scanner reads once, so a payment QR no longer opens Confirm twice`. Never the function or file changed. Networks, cases and reasons go in the body, so the title fits. A change nobody sees (a refactor, tests, docs) says in the same plain words what is simpler or true now. A TODO id goes in parentheses at the end, as in `(MOD320)`; never join clauses with `;`
- Name a change at the scope it has: a general capability in general words, never by the one case that prompted it, because the history is public and outlives that case
- A commit or PR body is short and reads like one person telling another: the bug as a few plain sentences or numbered steps a reader can retell, then the fix in a sentence, then what was tested. No restating the diff and no internal names where an everyday word does. A commit body is optional; a PR body puts the same words in [the PR template](../.github/pull_request_template.md), whoever or whatever opens it: `gh pr create --body` does not read that file, so read it first. Keep its table for every change someone can see and its screenshots for every screen change
- Do not hard-wrap commit messages; see [Task Workflow](task-workflow.md)
- Do not add agent attribution trailers, `Co-Authored-By` lines, or session links to commits or PR descriptions
- For a cross-stack feature, keep dependency-ordered commits that each build on their own (Core, then the Core provider or swap layer, then apps). Do not squash or re-split them without asking; that shape is what makes review and bisect work

## Publication Boundaries

- Treat branch creation or switching, commit, rebase, push, force-push, PR creation, issue creation, review replies, and thread resolution as separate actions; perform only what the user requested.
- `Commit` or `push` applies to the current branch unless the user names another target; branching conventions do not authorize changing it. If no upstream exists or the remote rejects the push, report it and ask instead of inventing a target.
- Follow the requested commit shape. Do not squash or split commits unless requested or required by repository policy.
- Before rebasing, fetch the intended upstream and verify the current branch, worktree, local changes, and target base. Rerun focused verification after resolving conflicts.
- A rebase or amended commit does not authorize a push. When rewritten history must be published, verify the remote branch and use `git push --force-with-lease` rather than an unconditional force push.
- Do not continuously rebase merely because upstream moved. Rebase for a real conflict, an explicit request, or a stated release requirement.
- While a PR is under review, do not amend or force-push per comment. Batch fixes in the working tree until the review round ends, then push one update so reviewers can diff against what they commented on.
