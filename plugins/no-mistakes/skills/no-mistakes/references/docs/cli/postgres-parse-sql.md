# `no-mistakes postgres parse-sql`

Pipe a JSON object with a required `sql` string and optional `fileName` label
to stdin. An array returns one report per input in order.

```sh
printf '%s\n' '{"sql":"SELECT 1","fileName":"one.sql"}' | no-mistakes postgres parse-sql
printf '%s\n' '[{"sql":"SELECT 1"},{"sql":"SELECT 2"}]' | no-mistakes postgres parse-sql
```

Read `statements` and `diagnostics` from each JSON report on stdout. SQL parse
diagnostics are part of a successful report. Invalid JSON or a missing `sql`
field causes a nonzero exit with an error on stderr.

For repeated in-process calls, use [parsePostgresSql](../../postgres-source.md).
