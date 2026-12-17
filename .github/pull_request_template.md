<!-- One row per thing a user, dapp or operator sees: the case, what should happen, what happened on main, what happens now. A short value in each cell, the value itself and never "wrong" or "fixed". Last, the nearest case that stays the same. When both apps change, give each app its own column in place of Before and After, each cell before → after, so one case reads across one row. Delete the table only when the change shows nowhere: a refactor, tests, docs. -->

| What | Expected | Before | After |
|---|---|---|---|
| | | | |

**Why:** <!-- What goes wrong today, in a few plain sentences or numbered steps a reader can retell, with one concrete case: the amount, screen or network. For a refactor, the rule written twice or the code nothing calls. For a feature, what the user could not do. -->

**What changed:** <!-- The fix in a sentence: what happens now, not the function that changed. One sentence per independent change; a numbered list in reading order when there are several or the diff is large. Name the precedent it follows ("as iOS already does"). For an architecture or data-flow change, add a ```mermaid diagram here under a bold **Before:** label and another under **After:**, the words the tables use, and outside any table, where GitHub shrinks a diagram. End with "No behavior change" when that is so. -->

**Proof:** <!-- What was tested, one result per Proof of Done row (skills/quality-checks.md): the test that fails on main, a live transaction, before and after numbers. What was not run, in one line. A result, not the commands that produced it. Attach a recording through GitHub's form, like the screenshots below. -->

<!-- Required when a screen changes: the same screen and state on main and on this branch, cropped to what changed, one table per affected platform; delete the table of a platform the change does not touch. Attach the images through GitHub's form so GitHub hosts them; never commit one, and never capture a secret screen or anything AGENTS.md#security keeps private. A new screen has no Before; write "not run" in a cell not captured. Delete both when no screen changes. -->

<table>
<tr><th colspan="2">iOS</th></tr>
<tr><th>Before</th><th>After</th></tr>
<tr><td></td><td></td></tr>
</table>

<table>
<tr><th colspan="2">Android</th></tr>
<tr><th>Before</th><th>After</th></tr>
<tr><td></td><td></td></tr>
</table>

<!-- Only when it applies, one line each:
**Behavior change:** what users or dapps see differently and no table row carries.
**Not in this PR:** the sibling left out and where it is tracked.
**Deploy:** a setting, migration or rollout order the change needs.
Closes #N
Leave out what the diff and CI carry: file paths and identifiers, command lists, test counts, checklists. A body that needs two Whys is two PRs.
When both apps change, the table and Why stay shared, then a ### iOS and a ### Android section, in that order, each with its own What changed, diagrams, Proof and Behavior change; what holds for both, like what was not run, goes in one line after them. -->
