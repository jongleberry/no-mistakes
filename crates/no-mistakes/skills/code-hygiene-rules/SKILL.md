---
name: code-hygiene-rules
description: "Load before adding or reviewing a lint, type-check, or coverage suppression (eslint-disable, oxlint-disable, @ts-ignore, @ts-expect-error, # noqa, # type: ignore, shellcheck disable, istanbul or c8 ignore), a rule turned off or a path excluded in lint config, or a code comment or docstring, including in a diff review. Lists the defects to avoid and the patterns that need a stated reason: suppressions, comments."
---

# Code hygiene rules

MUST NOT is a defect. SHOULD NOT needs a stated reason.

## Suppressions

- MUST NOT add an inline lint, type-check, or static-analysis suppression (`eslint-disable`, `oxlint-disable`, `biome-ignore`, `@ts-ignore`, `@ts-expect-error`, `# noqa`, `# type: ignore`, `# shellcheck disable`, `/* istanbul ignore */`, `/* c8 ignore */`) without a specific reason beside it that says why the rule does not apply there. "False positive" or "to make lint pass" alone is not a reason. Rust lint attributes follow `rust-rules`.
- SHOULD NOT suppress a finding that a code change could fix. Fix the code, or say why the fix is out of scope and link where it is tracked. A cast or `any` that silences the same check is not a fix; do not ask to swap a reasoned suppression for one.
- SHOULD NOT turn a rule off or exclude a path in lint, type-check, or coverage config without a reason beside the entry. A link to where the team recorded the decision is a reason.
- SHOULD NOT suppress more than the finding: a file-level or block disable when a next-line one works, or one directive that disables several rules or every rule.

## Comments

- MUST NOT leave a comment or docstring that the changed code contradicts: a parameter, return type, invariant, or behavior the code no longer has. Update or delete it in the same change.
- SHOULD NOT add a comment that restates the next line, narrates the change ("now uses X", "fixed per review"), or addresses the reviewer or the task. Change history belongs in the commit message.
- SHOULD NOT leave commented-out code. Version control keeps it.
