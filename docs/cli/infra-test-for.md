# `no-mistakes infra test-for`

The test mapping shows which infrastructure tests cover resources in a changed
file, making gaps in coverage visible.

Pass `--include-skipped` with JSON or YAML to get an object with `rows` and
`skipped_files`. The latter names configured Terraform files excluded by
the source policy. By default the command returns the rows as an array.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/infra-test-for.md)
In Node, pass `includeSkipped: true` to `infraTestFor(options)` for the same details.
