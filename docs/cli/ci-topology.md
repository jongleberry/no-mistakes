# `no-mistakes ci topology`

Workflow dependencies can cross file boundaries. The graph connects jobs,
reusable calls and workflow triggers, with diagnostics for structures the
analyzer cannot interpret.
The graph resolves both `./` and `$/` reusable workflows and actions locally.
A `$/` reference uses the commit of the file containing it and cannot specify
an `@ref`. The graph preserves the original spelling of each call.


| Topic | Outcome |
| --- | --- |
| [ci topology-impact](ci-topology-impact.md) | Affected workflows and jobs between revisions |

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/ci-topology.md)
