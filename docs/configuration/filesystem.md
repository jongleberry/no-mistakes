# Filesystem Configuration

Discovery boundaries determine which files supply evidence. By default,
JavaScript and TypeScript tests in `build`, `coverage`, `dist` and `target`
are left out of test plans. No file needs to import a test for its runner
to execute it.

With `filesystem.followBuildOutput: true`, tracked tests in these folders
are eligible for selection under the runner's own include and exclude rules.
Vitest still excludes `dist` by default. Keeping the defaults in a spread
preserves that exclusion. A project can replace the list with `exclude: []`.
A test in a build folder cannot displace an ordinary source file as an
import target. Configured skip directories still apply. Other output files enter the graph through imports or explicit inputs.
Imports into `fixtures` remain eligible by default.

Reverse queries for an output file can miss readers outside the graph.
A partial `dead-exports` result cannot establish that an export is unused.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/filesystem.md)
