# Changed-file checks

Changed-file checks associate paths with validation work. The resulting plan can
include checks beyond those inferred from test dependencies, including opt-in
Turborepo (`turbo.json`) and Nx (`nx.json`, `project.json`) task input mappings
that invalidate configured commands without scanning the repository unprompted.
Task inputs are matched the way the tool that owns them matches them, so a check
runs for the files that would miss that tool's cache. Where a pattern cannot be
read, the selection widens and a warning says so, because a skipped check costs
more than an extra one. Inputs Nx takes from dependency projects are followed,
so a library change runs the checks of the applications that use it.
Dependencies that Nx infers only from source imports are the exception:
`taskInputs` never follows them, by decision, and a warning says when that can
matter.

A check that needs imports followed names its project's source files in
`entrypoints`, which already follows them through the dependency graph. Teaching
`taskInputs` to do the same is not worth its cost:

- Nx hashes dependency projects, not imported files. Following that in a
  repository where one application reaches most libraries would select the check
  for close to every change.
- `taskInputs` reads configuration files. Following imports would make it build
  the dependency graph too.
- The result would still differ from Nx, because that graph does not read `.vue`
  imports, `.nxignore` or `nx-ignore-next-line`.

`entrypoints` costs one more line in each check. It follows the imports that
exist, so it is narrower than Nx: a library file nothing imports does not select
the check.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/checks.md)
