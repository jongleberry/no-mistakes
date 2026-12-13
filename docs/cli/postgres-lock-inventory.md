# `no-mistakes postgres lock-inventory`

Report PostgreSQL lock sites in the configured scope and compare them with the
optional baseline configured on the `postgres-lock-inventory` rule.

The command emits a structured report containing category counts, stable site
keys, baseline additions and stale entries, unmarked lock sites (`unmarked`
when `requireReasonComment` is configured), unresolved SQL inputs, and
unresolved summaries grouped by reason (`unanalyzedByReason`) and root-relative
directory (`unanalyzedByDirectory`). By default (`baselineUnanalyzed: false`),
an unresolved input is not lock-free and prevents baseline creation or pruning,
and the exit status is 0 for a clean report or a successful baseline rewrite and
1 when additions, stale entries, unmarked sites, or unresolved inputs remain.

When the rule sets `options.baselineUnanalyzed: true`, the baseline also records
unresolved inputs keyed by a stable fingerprint plus duplicate ordinal, with
reasons for reference and line numbers kept for diagnostics only. Line-only
edits preserve unresolved keys and pass. The report tracks unresolved growth in
`unanalyzedAdded` and unused allowances in `unanalyzedRemoved`. The exit status
is 0 when resolved sites and unresolved allowances match, or after
`--write-baseline` succeeds. Added or removed resolved sites, unresolved
growth, and unused (stale) unresolved allowances produce exit status 1. Legacy
baselines keyed by line number or per-file total remain readable until the next
`--write-baseline`, which converts them to fingerprint-keyed entries. A failed
whole-file scan still fails the check and prevents a baseline rewrite. A native
or embedded SQL parse error also blocks a rewrite when a reviewed lock from
that file disappears. Restore source analysis before retrying. The report lists
failed paths, lines, and reasons in `failedScans`. `unanalyzedAdded` can
summarize multiple reasons for a single count increase.

## Node API

`writeBaseline` defaults to `false`. The API returns the same structured
inventory report as the CLI. `analyzeProject({ reports: [{ type: "check" }] })`
uses the same check behavior and suppression accounting as `check()`.
