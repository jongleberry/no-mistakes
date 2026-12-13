# `no-mistakes infra`

Static infrastructure analysis connects resources, modules, outputs and tests.
The graph reflects declarations in source and cannot predict every instance
created at deployment.

| Topic | Outcome |
| --- | --- |
| [infra outputs](infra-outputs.md) | A Terraform or OpenTofu module exposes values to its parents. |
| [infra resource-refs](infra-resource-refs.md) | A resource change can affect other resources, modules and outputs. |
| [infra test-for](infra-test-for.md) | The test mapping shows which infrastructure tests cover resources in a changed file, making gaps in coverage visible. |

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/infra.md)
