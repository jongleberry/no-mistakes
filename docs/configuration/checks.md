# Changed-file checks

Changed-file checks associate paths with validation work. The resulting plan can
include checks beyond those inferred from test dependencies, including opt-in
Turborepo (`turbo.json`) and Nx (`nx.json`, `project.json`) task input mappings
that invalidate configured commands without scanning the repository unprompted.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/checks.md)
