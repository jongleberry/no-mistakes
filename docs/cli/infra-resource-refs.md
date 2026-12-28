# `no-mistakes infra resource-refs`

A resource change can affect other resources, modules and outputs. The report
identifies references to the selected infrastructure object.

Pass `--include-skipped` with JSON or YAML to get an object with `rows` and
`skipped_files`. The latter names configured Terraform files excluded by
the source policy. By default the command returns the rows as an array.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/infra-resource-refs.md)
In Node, pass `includeSkipped: true` to `infraResourceRefs(options)` for the same details.

If the resource address is unknown, the error names any skipped Terraform
files that could contain its declaration. A successful query stays quiet
on stderr when a file is listed in `filesystem.skipFiles`.
