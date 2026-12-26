# `postgres parse-sql`

SQL migration tools can inspect statement structure and parser diagnostics
without a live database. The command returns the same versioned
[source facts](../postgres-source-api.md) as Node’s `parsePostgresSql`.
Each source keeps its own diagnostics and position in the batch.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/postgres-parse-sql.md)
