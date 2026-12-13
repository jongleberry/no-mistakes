<!-- cspell:ignore baselined -->

# Check baseline ratchet

A baseline allows existing PostgreSQL analysis gaps and advisories while failing the check when new debt appears.

The file path is relative to the repository root. The leading dot in
`.baseline.json` keeps the artifact out of split configuration discovery.

The first write captures active debt. Subsequent writes prune stale entries and
preserve the ceilings for entries still present. New sites still fail. A
missing baseline fails ordinary checks. Baseline writes require enabled checks
and a complete report. A run preserves SQL entries when the corresponding SQL
profile does not cover that file. When an occurrence matches during refresh,
its single slot retains profile memberships that the run did not check.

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
Whitespace inside an unterminated quoted value remains significant, including
trailing spaces. The final line ending is ignored.

## SQL examples

With the gate enabled, SQL recovery gaps in configured PostgreSQL analyses
use the shared baseline. Definite rule violations keep their configured
severity and rule-specific suppressions. The configured rule policy also
applies to unknown UX-lock isolation, unresolved row or transaction proofs,
and unknown or unparseable SQL in standalone builders that never reach an
executor.

A call to a configured `execute` function becomes a new `unanalyzable` site
when its SQL argument remains opaque.

A SQL-looking member call such as `client.query("SELECT id FROM orders")`
in a configured PostgreSQL scan belongs to `unproven-query` when check recovers
a statement head and cannot prove the executor. An inline object literal
argument (such as `client.query({ text: ... })`, not an identifier-bound object
variable) can supply a statically recoverable `text` property, including SQL
from alternatives of a conditional expression. This also applies to low-effort
scans. Edits to SQL recovered from a local constant change the fingerprint.
An acknowledged analysis gap can still yield a violation if a rule proves one.
Dynamic Rust and Python arguments such as a Rust `format!` invocation or a
Python f-string use their source tokens to distinguish interpolation changes.

## Advisory examples

Incomplete analysis can leave a directive unverified. An ordinary advisory can also fail the gate when it first appears.

## Report

`baselineRatchet` in the structured check report contains the baseline path,
whether the command wrote it, counts by kind, and the `new`, `baselined`,
`exempted`, and `stale` entries. A new or stale entry fails the CLI check.
