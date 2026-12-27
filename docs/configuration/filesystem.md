# Filesystem Configuration

Discovery boundaries determine which files supply evidence. By default,
JavaScript and TypeScript tests in `build`, `coverage`, `dist` and `target`
are left out of test plans. No file needs to import a test for its runner
to execute it.

With `filesystem.followBuildOutput: true`, tracked tests in these folders
are eligible for selection under the runner's own include and exclude rules.
Vitest 4 removed the default `dist` exclusion. Discovery applies that
exclusion when the local package requires an earlier version, including
when a config spreads the defaults. An unknown version keeps tests eligible.
A project can replace the defaults with `exclude: []`.
A test in a build folder cannot displace an ordinary source file as an
import target. Configured skip directories still apply. Other output files enter the graph through imports or explicit inputs.
Imports into `fixtures` remain eligible by default.

Reverse queries for an output file can miss readers outside the graph.
A partial `dead-exports` result cannot establish that an export is unused.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/filesystem.md)

## Source contents

A file excluded by `filesystem.skipFiles`, `filesystem.maxFileSize` or
`filesystem.skipMinified` stays in the inventory. An import can still point to
it and a change to it can select an importing test. Its own imports, exports
and calls are unavailable. Reports that need this evidence can be incomplete,
just as for an unreadable source.

The default limit of 1,000,000 bytes applies to JavaScript, TypeScript, Java and Kotlin.
Large SQL schemas and lockfiles remain available. Explicit file exclusions and
minified JavaScript detection are opt-in.
