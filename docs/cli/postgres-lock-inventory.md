# `no-mistakes postgres lock-inventory`

The inventory identifies lock sites and compares them with a shrinking baseline,
separating newly introduced locks from existing debt. It reads exactly one
enabled `postgres-lock-inventory` rule application so the selected configuration
owns the scan scope and baseline location. Its site list covers the complete current
inventory for successfully scanned files, including sites already allowed by
the baseline.

Paged SELECTs can reuse module-local SQL fragments across queries. The inventory
checks each finite combination of optional filters, cursor predicates and locking
suffixes. A lock on one path counts even when the other pages take no lock.

A search helper can add a fixed LIKE predicate per word and a CASE expression
for ranking without obscuring the read. When a length guard bounds the loop,
the inventory checks every repetition count consistent with earlier checks
for an empty array parameter. For example, if the helper already returned on
an empty array, a later empty branch cannot contribute a lock. A lock in any
reachable version counts, including one appended after the helper. Unknown SQL
text still leaves a gap in the inventory.

With reason tracking enabled, the report also counts declared
order-only and user-experience locks separately from SQL lock types. Order-only
sites identify the upstream lock when named. Reason changes leave baseline
identity intact.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/postgres-lock-inventory.md)
