# `postgres`

PostgreSQL analysis makes schema evidence and lock usage visible for review.

| Topic | Outcome |
| --- | --- |
| [postgres parse-sql](postgres-parse-sql.md) | SQL source facts expose statement structure and parser diagnostics without a database connection. |
| [postgres catalog](postgres-catalog.md) | A schema catalog captures database structure independently of migration replay. |
| [postgres lock-inventory](postgres-lock-inventory.md) | The inventory identifies lock sites and compares them with a shrinking baseline, separating newly introduced locks from existing debt. |

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/postgres.md)
