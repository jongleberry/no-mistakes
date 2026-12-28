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
just as for an unreadable source. A skipped queue processor cannot supply
job names for queue edges. [Terraform outputs](../cli/infra-outputs.md) list
skipped inputs so you can see which files might explain a missing result.

The default limit of 1,000,000 bytes applies to JavaScript, TypeScript, Java and Kotlin.
Large SQL schemas and lockfiles remain available. Explicit file exclusions and
minified JavaScript detection are opt-in.

## Vendored files

Committed third-party scripts can dominate parse time even when the active
rule checks SQL. A route scanner can also mistake examples in Swagger UI for
application endpoints. A dedicated folder with a unique name, such as
`swagger-ui-5.29.1`, is a good candidate for `filesystem.skipDirectories`.
A name matches at any depth, including first-party folders with the same name.
A path limits the exclusion to one tree, but queues and graph checks can still
read that tree to connect producers and consumers.

When third-party scripts share a directory with application code, a
root-relative `filesystem.skipFiles` entry keeps the rest of the directory
available. Imports from application code still point to the listed files.
The listed files cannot supply their own imports. For example, `import-usages`
omits them from `files` and records them in `warnings` without writing a
warning to stderr. The default
size limit leaves smaller bundles eligible, and optional minified detection
can also exclude first-party JavaScript.
