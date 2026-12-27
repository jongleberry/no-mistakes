# Filesystem Configuration

Discovery boundaries determine which files supply evidence. Excluding generated
directories reduces irrelevant results, but a skipped file cannot supply a
missing dependency. `filesystem.followBuildOutput` controls whether dependency
queries follow imports into tracked build-output folders (`build`, `coverage`,
`dist`, `target`), while `fixtures` stays followed automatically.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/filesystem.md)

## Source contents

A file excluded by `filesystem.skipFiles`, `filesystem.maxFileSize` or
`filesystem.skipMinified` stays in the inventory. An import can still point to
it and a change to it can select an importing test. Its own imports, exports
and calls are unavailable. Reports that need this evidence can be incomplete,
just as for an unreadable source.

The default limit of 1,000,000 bytes applies only to JavaScript and TypeScript.
Large SQL schemas and lockfiles remain available. Explicit file exclusions and
minified JavaScript detection are opt-in.
