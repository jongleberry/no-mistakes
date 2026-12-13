# `no-mistakes tests plan`

The plan identifies tests relevant to a change. It records selection reasons and
fallback decisions so reviewers can judge the scope of the proposed run.

A known Playwright match can establish which project owns a file. An
unresolved exclusion keeps broader selections in the plan.

A later spread can replace a Playwright profile and its entire project list.
An explicit profile after that spread restores a known selection.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/tests-plan.md)
