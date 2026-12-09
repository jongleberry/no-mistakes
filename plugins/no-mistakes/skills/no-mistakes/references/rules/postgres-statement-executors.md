For Rust SQLx, configure `postgres-bounded-statements`, `postgres-explicit-columns`,
`postgres-no-offset`, or `postgres-no-transformed-uuid-predicates` at max effort.
Use a qualified SQLx path or explicit import for the configured function or macro.
`postgres-sql-statement-policy` only scans embedded SQL in TypeScript and
JavaScript. See the
[Rust executor configuration](../docs/configuration/rules.md#rust-sqlx-executors).

For Python PostgreSQL statement checks, configure the driver import, select
`executorNames: [execute]`, and include the intended Python sources. See the
[Python executor configuration](../docs/configuration/rules.md#python-psycopg-executors).
