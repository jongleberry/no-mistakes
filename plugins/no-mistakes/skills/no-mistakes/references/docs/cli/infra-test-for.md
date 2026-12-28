# `no-mistakes infra test-for`

List the test files that cover the resources defined in a Terraform/OpenTofu file.

```sh
no-mistakes infra test-for infra/envs/prod/main.tf --format paths
```

The test convention is configuration-driven — nothing is hardcoded. Set
`infra.terraform.test.testGlobs` (anchored at the module directory, or at
`testRoot` when set). With `test.match: resource` (the default) only tests whose
contents reference an address declared in the `.tf` file are returned; with
`test.match: module` every test in the module directory is returned.

`tfFile` must exist or be known to Git as deleted. A mistyped path returns an
error; a valid file with no matching tests returns an empty list.

Pass `--include-skipped` with JSON or YAML to get an object with `rows` and
`skipped_files`. The latter names configured Terraform files excluded by
the source policy. By default the command returns the rows as an array.
In Node, pass `includeSkipped: true` to `infraTestFor(options)` for the same details.
