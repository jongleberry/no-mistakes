For Rust SQLx, configure `postgres-bounded-statements`, `postgres-explicit-columns`,
`postgres-no-offset`, or `postgres-no-transformed-uuid-predicates` at max effort.
Use a qualified SQLx path or explicit import for the configured function or macro.
The same SQLx configuration enables `postgres-sql-statement-policy`,
`postgres-required-predicates`, `postgres-sql-shape-policy`, `postgres-grouping-not-aggregation`, `postgres-no-duplicate-keyed-lookups`, `postgres-no-test-state-mutation`, `postgres-conflict-ordering`, `postgres-idempotent-insert`, `postgres-no-unbounded-sql-identifier`, `postgres-lock-inventory`, `postgres-lock-reason`, and `postgres-lock-ordering`. `postgres-lock-written-rows-only` and
`postgres-require-query-annotation` also prove awaited Rust SQLx transactions
and leading comments. See the
[Rust executor configuration](../docs/configuration/rules.md#rust-sqlx-executors).

For Python PostgreSQL statement checks, configure the driver import
(`psycopg` with `executorNames: [execute]`, or `psycopg2` with
`executorNames: [execute]` / `[execute, executemany]`), and include the
intended Python sources. For Django cursors, use `importSpecifier: django.db`
and `executorNames: [execute]`. Both the database module and its `connection`
can be imported under an alias. See the
[Python executor configuration](../docs/configuration/rules.md#python-psycopg-executors).

For C# Npgsql statement checks, configure `importSpecifier: Npgsql`, select the
command execution methods in `executorNames` (for example `ExecuteReaderAsync`),
and include the intended C# sources. See the
[C# Npgsql executor configuration](../docs/configuration/rules.md#c-npgsql-executors).

For Swift PostgresNIO statement checks, configure `importSpecifier: PostgresNIO`,
select `executorNames` (for example `[query, simpleQuery]`), and include the
intended Swift sources. See the
[Swift PostgresNIO executor configuration](../docs/configuration/rules.md#swift-postgresnio-executors).
