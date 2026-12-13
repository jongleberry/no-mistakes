# Changed-file checks

The `checks` block configures the generic validation commands that
[`no-mistakes impacted-checks`](../cli/impacted-checks.md) emits in addition to
test commands derived from the test-plan engine.

When both a superseding command and a covered command are selected, the plan
retains the superseding command with both sets of changed files. This applies
to commands selected through `always: true`, including an empty change list.
Both command names must be unique in the configuration. Each covered entry
omits `supersedes` and has one superseding entry. Identical commands run once
with the name of the first configured entry that covers another selected check.
If a framework selects those command arguments, the report keeps `kind: test`.

The `ts` glob also matches `.d.ts`. `fileArgs: none` avoids passing configuration
files to a per-file linter and retains the command when a matched file is
deleted. `impacted-checks` does not
discover generic commands from package scripts or CI workflows.
