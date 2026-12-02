# PostgreSQL lock reason

Enable `postgres-lock-reason` to require a reason comment on every configured
PostgreSQL row lock, table lock, advisory lock, and lock helper call in
production SQL.

The rule is off by default and defaults to `severity: advisory` (non-failing).
Raise a rule application to `severity: error` once existing production locks
are documented. Exclude test files and test helpers via `include` / `exclude`
or the referenced project's `postgres` scope.

Each lock site needs a comment in the same SQL statement or on contiguous lines
directly above the statement or executor/helper call. Begin the reason with
the configured marker, which defaults to `lock-reason`, followed by a colon and
two non-empty labelled parts.

```sql
-- lock-reason: prevents: double refund; writer: refund worker retry
SELECT id FROM refunds WHERE id = $1 FOR UPDATE;
```

- `prevents:` names the race or invariant failure the lock prevents.
- `writer:` names the competing writer the lock serializes against.
- `no-mistakes: deadlock-safe -- ...` does not satisfy `postgres-lock-reason`.

Use `category: ux` for locks that avoid user-facing contention. A waiting
`SERIALIZABLE` transaction can still abort with `40001`. Use
`READ COMMITTED` with `lock_timeout` for these locks. When isolation is
unknown, the configured `unanalyzable` policy applies.

Use `marker` to set the comment prefix and `maxUnmarked` to set the maximum
number of unsuppressed lock sites without a marker. Lower the ceiling when the
rule reports a lower count.

Configure executor selection (`importSpecifier`, `executorNames`,
`executorFactoryNames`, `executorTypeNames`, `executorOptionProperties`,
`executorOptions`, `trustedSqlTags`), `sqlInclude`, `helpers`, and
`unanalyzable` (`report`, `advise`, or `ignore`; default `advise`). Unresolved
SQL, parse failures, stored routine bodies, truncated alternatives, and
unresolved executor receivers never pass as reasoned even when a comment is
nearby.

When `postgres-lock-reason` shares executor configuration with
`postgres-lock-inventory`, both rules reuse one prepared SQL and lock-site
projection. Ordinary `check --format json`, `check()`, and
`analyzeProject({ reports: [{ type: "check" }] })` expose findings and
advisories.

See the [rule contract](https://github.com/jongleberry/no-mistakes/blob/main/docs/rules/postgres-lock-reason.md).
