<!-- cspell:ignore baselined -->

# Check baseline ratchet

Review `baselineRatchet.complexityMoves` before pruning. Compare the named
function in `sources` with the proposed file and line in `candidates`. Only a
person who verified the move should run `no-mistakes check --write-baseline
--transfer ID` with its `transferId`, or await `writeCheckBaseline({ root,
transfer: id })`. Reuse the same root and config. Run a full check without
selectors or growth. Repeat for each move. An ambiguous group has no ID.
A stale ID fails without writing. The command leaves unrelated findings and
stale entries in place, so the resulting check may still fail.

Use a check baseline to adopt failure-on-growth for existing PostgreSQL analysis
gaps and advisory findings. Commit the baseline with the repository
configuration. Upgrade CLI and Node config readers before committing
`baselineRatchet`. Remove the key before downgrading to a version that lacks
baseline support.

```yaml
baselineRatchet: .no-mistakes/.baseline.json
```

The file path is relative to the repository root. The leading dot in
`.baseline.json` keeps the artifact out of split configuration discovery.

```sh
no-mistakes check --write-baseline --format json
no-mistakes check --write-baseline --allow-growth --format json
no-mistakes check --format json
```

The first write captures active debt. Subsequent writes prune stale entries and
preserve the ceilings for entries still present. New sites still fail unless
you opt in with `--write-baseline --allow-growth`, which rewrites the
baseline to the current counts (including increases from a recall gain) and
reports each grown kind with its previous count, current count, added count,
and per-file additions. `--allow-growth` requires `--write-baseline` and works
on the first write too. If you deleted a tracked baseline, restore it before
rewriting it. A missing baseline fails ordinary checks. Baseline writes require
enabled checks and a complete report. A run preserves SQL entries when the corresponding SQL
profile does not cover that file. When an occurrence matches during refresh,
its single slot retains profile memberships that the run did not check.
Generate the baseline with the same
configuration and analysis effort as CI.

## Storage and migration

Paths ending in lowercase `.jsonl` select version 2 JSON Lines. All other
paths keep the version 1 JSON document with its `entries` array. The first
line of version 2 is `{"version":2}`. Each following line contains one
compact JSON entry, in deterministic order, with no shared commas or array
delimiters. An empty baseline contains only the header. Blank records, unknown
versions and duplicate sites fail validation.

Upgrade all readers first. Move the existing file with
`git mv .no-mistakes/.baseline.json .no-mistakes/.baseline.jsonl`, change
`baselineRatchet` to `.no-mistakes/.baseline.jsonl`, then run
`no-mistakes check --write-baseline` with the CI settings. The new path
accepts the moved version 1 document and converts it on refresh. Review the
pruned entries and commit the move and config together. Starting at a missing
path would accept current debt as a new baseline. To roll back, restore the
version 1 file and matching configuration together.

Git can merge edits separated by unchanged records. Adjacent changes and
insertions at the same position can still conflict. For competing changes to
one site, review the intended allowance before refreshing the merged file.

## Entry semantics

Each entry records a kind, a repository-relative file, a fingerprint, and an
occurrence count. Entries can include opaque `analysisProfiles` identifiers so
refresh can preserve debt outside the active producer scope. A DDL-only run
preserves allowances for stored routine bodies that require the full SQL
projection. Identical fingerprints with different profile sets have separate
occurrence counts.
Kinds are `unanalyzable`, `unproven-query`, and `advisory:<rule>`. An extra
identical occurrence uses an additional slot.
SQL fingerprints omit physical source locations. Editing the SQL or moving it
to another file requires fixing or explicitly exempting the new site.
When a call takes its SQL from a local variable, the fingerprint covers every
value assigned to that variable, through aliases, `+=`, a builder call, and the
`text` of a query object. It does not cover a destructured variable, a parameter
default, a part interpolated into a template, or SQL held in a Rust or Python
variable. Editing the SQL in these places keeps the old allowance, so review such
edits by hand.

A finding about a whole file, such as a size limit, an uncovered route or a
missing `package.json` field, has no line of its own. Its fingerprint uses what
the finding is about, for example the dependency or the missing file, and not the
text of line 1. `forbidden-workspace-closure`, `workflow-topology-policy` and
`package-json-nested-workspace-coverage` report several subjects on one line of a
manifest or workflow, so their fingerprints name the subject on every line: a row
for an unapproved dependency on `mail` does not cover one on `queue`. When one
finding lists several entries, such as `missing nested workspace entries: a, b`,
the whole list is the subject. After you fix only some of them, the shorter list is
new: run `no-mistakes check --write-baseline --allow-growth` and review the change.
A parse failure, and a rule that falls back to line 1 because it
cannot find the real line, still use that text.

Current-format baselines can also gain new rows (or show stale joined targets
on `workflow-topology-policy`) after upgrading where a replacing `message`
previously collapsed several findings on one line into a single row. Review
those rows and run `no-mistakes check --write-baseline --allow-growth`.

Baselines written by 0.117.0 or earlier use older fingerprints that include the
finding text. Any entry with a `message` can show new and stale rows after
upgrading — including where a `message` used to replace the rule's text (and
previously collapsed findings on one line now separate into distinct rows),
where only the separator or placement changed, or where the rule previously
ignored `message`. Review those rows and run
`no-mistakes check --write-baseline --allow-growth`. Findings whose text is
unchanged keep matching the old fingerprint until
`no-mistakes check --write-baseline` updates the baseline; a change that the old
fingerprint missed stays hidden until you refresh once after upgrading.
Whitespace inside an unterminated quoted value remains significant, including
trailing spaces. The final line ending is ignored.

## SQL examples

With the gate enabled, SQL recovery gaps in configured PostgreSQL analyses
use the shared baseline. Definite rule violations keep their configured
severity and rule-specific suppressions. The configured rule policy also
applies to unknown UX-lock isolation, unresolved row or transaction proofs,
and unknown or unparseable SQL in standalone builders that never reach an
executor.

Given a configured executor `execute`, this call is a new `unanalyzable` site
when its SQL argument remains opaque.

```ts
execute(buildOrderQuery(request));
```

Use a static statement and bind values to make the SQL analyzable.

```ts
execute("/* list-orders */ SELECT id FROM orders WHERE account_id = $1 LIMIT 50", [accountId]);
```

A SQL-looking member call such as `client.query("SELECT id FROM orders")`
in a configured PostgreSQL scan belongs to `unproven-query` when check recovers
a statement head and cannot prove the executor. An inline object literal
argument (such as `client.query({ text: ... })`, not an identifier-bound object
variable) can supply a statically recoverable `text` property, including SQL
from alternatives of a conditional expression. This also applies to low-effort
scans. Edits to SQL recovered from a local constant change the fingerprint.
Low-effort scans also follow local imports and re-exports of literal constants.
A final explicit `text` or `["text"]` wins over earlier properties and spreads.
Static string concatenations and standalone `VALUES` count toward the baseline.
The legacy member-query fields keep their original eligibility.

An unresolved imported initializer, imported builder call, or possible later
overwrite of `text` produces a warning. A refresh keeps unmatched
`unproven-query` allowances in that file because the old fingerprints carry
no call location. Supply a static final value and rerun the scan to prune them.
Configure the executor's import, factory, or type so the relevant rules can
check its SQL.

For an intentional SQL analysis gap, put the reason on the call's line or on
the preceding line. For a standalone SQL statement, use the same directive
with a `--` comment. Use `//` in Rust and `#` in Python for configured executors
in those languages. The directive applies to the SQL analysis gap and the
unproven-receiver gate. Rules can still report violations they prove.
Dynamic Rust and Python arguments such as a Rust `format!` invocation or a
Python f-string use their source tokens to distinguish interpolation changes.

```ts
// no-mistakes-unanalyzable: The offline import supplies a tenant-specific statement.
execute(loadImportStatement());
```

## Advisory examples

For `advisory:complexity`, refresh an older baseline with
`no-mistakes check --write-baseline` **before** reformatting. The old fingerprint
needs the original declaration line to match. After refresh, named functions
match by file and qualified symbol. Anonymous functions and targets containing
`#` still use the reported line to distinguish sites.

The CLI and batched Node checks use the same scope for queue and disable
directive advisories. Deleting an in-scope file makes its advisory allowance
stale, so a refresh prunes it. Files excluded by the producer configuration
keep their allowances. For SQL advisories attributed to an imported SQL helper
(including required-predicate and SQL shape-policy advisories), each executor
call consumes an allowance while the advisory remains grouped at the helper.
Refresh records the executor's path in `analysisProfiles` and uses it to check
whether that allowance was observed. When a covered executor file is renamed or
moved away (so the recorded executor path no longer exists) while the imported
helper SQL is unchanged, the new executor path inherits the covered allowance
and `--write-baseline` updates the recorded owner profile in place; fixing an
existing executor in place while adding a separate caller reports the old owner
as stale and the new caller as new, and partial runs that exclude the old
executor never transfer its allowance. Existing baselines without executor-owner
profiles or with pre-upgrade advisory fingerprints remain readable on newer
versions: `no-mistakes check --write-baseline` migrates matched active entries
to the current prose-free fingerprints and adopts executor-owner profiles while
continuing to prune stale entries and reject new debt. If a pre-upgrade
ownerless allowance on an imported helper already has all of its callers fixed
before the first refresh (the helper itself executes no SQL and no uncovered
file imports it), `check` reports the entry as stale and `--write-baseline`
prunes it. An append to a builder parameter alone does not count as execution.
The explicit columns rule can inspect such fragments directly, so its
allowances remain protected. With a live connection, standalone shape checks
can still identify stale entries when all enabled shapes are independent of
the catalog. A mixed policy retains the allowance because the old fingerprint
does not identify which shape produced it.

Because older CLI and
Node readers cannot match refreshed entries that use the newer fingerprints or
carry executor-owner profiles, upgrade every reader sharing the baseline before
committing a refresh, and restore the pre-refresh baseline if rolling back to an
older reader. For advisory `coverage-patch` findings, each uncovered changed
line includes its innermost enclosing named declaration in its fingerprint when
available (TypeScript/JavaScript, Rust, C#, Swift, and Python), falling back to
the normalized line when outside a named declaration or in an unsupported
extension; parse or read failures for supported languages report in `incomplete`
with a warning instead of degrading the baseline. Existing count-based line
allowances remain readable and upgrade to declaration-scoped entries on the next
`--write-baseline` refresh.

[Coverage declaration identities](../../rules/coverage-patch.md) distinguish
overloads, property and event accessors, and qualified implementation paths.
Older fingerprints that grouped distinct declarations can appear as a stale
allowance paired with a new miss after upgrading.

If you ever need to regenerate a tracked baseline from scratch instead of
refreshing it in place, commit the removal of the tracked baseline first
(`git rm <baseline>` and commit; deleting the file or only staging the deletion
is rejected), then run `no-mistakes check --write-baseline` and commit the new
file. Regenerating from scratch accepts all currently active debt, including any
debt added since the previous baseline, so only run it on a clean `main` branch.
For advisory findings about unused rule options, refresh uses the application
that owned the allowance. Rule selectors preserve unverified disable-directive
allowances during a partial check.

An incomplete rule can also leave a directive unverified. For example, a
Vitest root and project can statically agree on `fileParallelism`; a
next-line directive that suppresses nothing then records an
`advisory:unused-disable-directive` allowance. If the root later reads
`process.env.PARALLEL`, the audit cannot compare the two settings. When a
file-level directive hides that diagnostic, refresh defers judgment on the
project directive instead of marking its allowance stale. Repeating
`no-mistakes check --write-baseline` preserves the allowance and leaves the
baseline byte-for-byte unchanged.

A rule application with `severity: advisory` can produce a new gate failure
through its ordinary advisory finding. Fix the finding as you would the same
rule at error severity. For an intentional exception, give a reason in the
existing rule-specific directive.

```ts
// no-mistakes-disable-file no-empty-or-comments-only-files: Generated adapters replace this placeholder.
// Adapter placeholder.
```

## Report

`baselineRatchet` in the structured check report contains the baseline path,
whether the command wrote it, counts by kind, the `new`, `baselined`,
`exempted`, and `stale` entries, and an optional `growth` summary when
`--write-baseline --allow-growth` (or `writeCheckBaseline({ allowGrowth: true })`)
accepted newly added debt. A new or stale entry fails the CLI check.
Prune stale entries with `check --write-baseline` after making the SQL
analyzable, proving the receiver, resolving the advisory, or removing the site.
