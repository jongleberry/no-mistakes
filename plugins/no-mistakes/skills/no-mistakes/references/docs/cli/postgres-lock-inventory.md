# `no-mistakes postgres lock-inventory`

Report PostgreSQL lock sites in the configured scope and compare them with the
optional baseline configured on the `postgres-lock-inventory` rule. The command
uses exactly one enabled `postgres-lock-inventory` rule application from the
selected configuration; zero or multiple enabled applications are a
configuration error.

```sh
no-mistakes postgres lock-inventory --root . --config .no-mistakes.yml
```

The command emits a structured report containing category counts, stable site
keys, baseline additions and stale entries, unmarked lock sites (`unmarked`
when `requireReasonComment` is configured), unresolved SQL inputs, and
unresolved summaries grouped by reason (`unanalyzedByReason`) and root-relative
directory (`unanalyzedByDirectory`). The `sites` array is the complete current
inventory for successfully scanned files, including sites already present in
the baseline; `added` and `removed` are the baseline comparison. By default
(`baselineUnanalyzed: false`),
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
growth, and unused (stale) unresolved allowances produce exit status 1. A failed
whole-file scan still fails the check and prevents a baseline rewrite. A native
or embedded SQL parse error also blocks a rewrite when a reviewed lock from
that file disappears. Restore source analysis before retrying. The report lists
failed paths, lines, and reasons in `failedScans`. `unanalyzedAdded` can
summarize multiple reasons for a single count increase. Use `unanalyzed` or
`unanalyzedByReason` for individual reasons.

`--root` selects the project root. `--config` selects its no-mistakes
configuration. Set the baseline path in the rule's `options.baselineFile` (or
its `baseline` alias); it defaults to `.no-mistakes/postgres-locks.json`. There
is no command-line baseline path. A missing baseline is treated as empty, so
current sites appear as additions until the initial baseline is written.

## Write a baseline

Use `--write-baseline` only after reviewing the inventory:

```sh
no-mistakes postgres lock-inventory --root . --config .no-mistakes.yml --write-baseline
git add .no-mistakes/postgres-locks.json
no-mistakes check --root .
```

When the configured baseline does not exist, the explicit option creates the
initial baseline if every selected file can be scanned. This requirement also
applies with `baselineUnanalyzed: true`. Upgrade every CLI and Node reader of a shared baseline before
rewriting it with fingerprinted unresolved keys. When downgrading a reader, restore the
pre-rewrite baseline alongside it. A deleted tracked baseline must first be restored; deletion
cannot reset the ratchet. Add a new file to Git before checking it. For an existing baseline, writing may prune stale removed-site entries (and,
when `baselineUnanalyzed: true`, lowered unresolved counts), but refuses to
accept new sites, unresolved growth, or (when `baselineUnanalyzed: false`)
proceed while SQL remains unresolved. To accept an intentional addition, copy
its `file`, `category`, and `key` from the report's `added` array into the
catalog as one compact JSON line in key order. Commit that entry alongside the change that
introduces the lock. Run the writer after reviewing any stale entries you want
to prune.

If unresolved executor SQL blocks adoption, either use the rule's `include` and
`exclude` (and `sqlInclude`) to start with paths whose SQL can be analyzed, or
set `baselineUnanalyzed: true` on the rule so `--write-baseline` ratchets both
resolved sites and unresolved counts downward together. Use
`unanalyzedByReason` and `unanalyzedByDirectory` in the report to prioritize
which unresolved inputs to fix first. A malformed baseline causes the
standalone command to exit with an error. The same input produces an
`invalid-baseline` finding during `no-mistakes check`.

Baseline keys use root-relative file, category, token-normalized statement,
and a duplicate ordinal within the file. Comments, whitespace, and line moves
do not change keys. SQL literal or operator changes and file renames produce
new keys. Adding one lock to a statement changes the keys of its other locks
because they share the statement fingerprint. Suppression directives do not
change inventory counts or baseline membership.

## Node API

The asynchronous Node API is:

```js
const report = await noMistakes.postgresLockInventory({
  root: ".",
  config: ".no-mistakes.yml",
  writeBaseline: false,
});
```

`writeBaseline` defaults to `false`. The API returns the same structured
inventory report as the CLI. `analyzeProject({ reports: [{ type: "check" }] })`
uses the same check behavior and suppression accounting as `check()`.

## Catalog format

The catalog keeps the default path `.no-mistakes/postgres-locks.json` so
existing configurations still find it. It uses JSON Lines despite the suffix.
The first line is `{"version":2}`. Each following line holds one resolved
site or unresolved allowance. The writer sorts both together by key and ends
the file with a newline. Independent edits can merge without changing commas
on neighboring records. Edits at the same insertion point can still conflict.

Version 1 documents are rejected even on write. To regenerate from a clean,
reviewed revision, temporarily set `baselineFile` to an unused path such as
`locks.next.jsonl`. Run `no-mistakes postgres lock-inventory --write-baseline`,
review all sites and allowances against the old catalog, replace the original
with the new file and restore the setting. Commit the replacement and the
tool upgrade together.
