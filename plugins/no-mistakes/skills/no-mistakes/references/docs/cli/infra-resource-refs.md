# `no-mistakes infra resource-refs`

List the resources, modules, and outputs that reference a given Terraform/OpenTofu
resource or data source.

```sh
no-mistakes infra resource-refs aws_route53_record.foo --format json
```

The address is the canonical `<type>.<name>` form (`aws_route53_record.foo`) or
`data.<type>.<name>` for data sources. Each result is a referencing block address
plus the file it lives in. Requires `infra.terraform.moduleRoots` in config.

The address must be declared in the analyzed Terraform files. A misspelled or
undeclared address returns an error even when no references match; a declared
address with no references returns an empty list.

Pass `--include-skipped` with JSON or YAML to get an object with `rows` and
`skipped_files`. The latter names configured Terraform files excluded by
the source policy. By default the command returns the rows as an array.
In Node, pass `includeSkipped: true` to `infraResourceRefs(options)` for the same details.

If the resource address is unknown, the error names any skipped Terraform
files that could contain its declaration. A successful query stays quiet
on stderr when a file is listed in `filesystem.skipFiles`.
