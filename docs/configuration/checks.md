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
Dependencies that Nx infers only from source imports are the exception: they are
not followed, and a warning says when that can matter.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/checks.md)
