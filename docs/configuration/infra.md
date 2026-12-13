# Infrastructure (Terraform/OpenTofu)

Terraform test globs and the `resource` or `module` match mode are validated
when configuration loads, including for commands outside `infra`.

The `infra.terraform` block enables the [`infra`](../cli/infra.md) command. No
Terraform analysis runs unless `moduleRoots` is set — there are no default-on
conventions.

## Limits

Parsing is structural HCL only (via `hcl-rs`); expressions are never evaluated.
`for_each`/`count` are not expanded and registry/remote module sources are not
followed. These are intentional heuristic limits.
