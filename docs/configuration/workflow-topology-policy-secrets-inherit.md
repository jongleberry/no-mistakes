# Workflow secrets inherit policy

The [`workflow-topology-policy`](../rules/workflow-topology-policy.md)
option `forbidSecretsInherit` prohibits `secrets: inherit` on reusable
workflow calls. Callers then pass each secret by name instead of forwarding
every available secret.

`false` is the default and reports nothing. The match is the exact string
`inherit`. `Inherit` does not match. A quoted `"inherit"` does.

A call with no `secrets` key, and a call with `secrets: {}`, pass no secrets
and are quiet. The ban applies to local `./` calls and to remote
`owner/repo/.github/workflows/name.yml@ref` calls. A job that does not call a
reusable workflow is ignored, even if it contains the text `secrets: inherit`.

This option does not change secret-inventory completeness. With the ban off,
`secrets: inherit` still passes caller secrets through to the inventory check.
No automatic fix is applied.

CLI `check`, async Node `check({ root, config })`, and `analyzeProject()` check
reports read this same YAML option and return the same findings and suppressions.
