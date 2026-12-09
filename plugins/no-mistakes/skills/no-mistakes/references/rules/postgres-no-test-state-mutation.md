`postgres-no-test-state-mutation` supports `low` for configured test SQL,
bounded source helpers, and finite inline Vitest row selections;
complete banned statements before opaque SQL remain findings, while unknown
tails follow `unanalyzable`. See its
Effort section.

To keep test SQL from changing shared PostgreSQL state, enable
`postgres-no-test-state-mutation` with explicit `testGlobs`, optional
`helperRoots`, and an executor `importSpecifier` (or inherit one from the
selected project's `postgres` block). It bans schema DDL, `TRUNCATE`,
`ALTER SYSTEM`, replication-role changes, and `pg_sleep` in executed test SQL.
Move schema setup into migrations and inject a throwing executor for failure
tests. See test state mutation.
