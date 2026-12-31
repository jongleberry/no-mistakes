# Config Discovery

Configuration discovery determines which settings apply to a project. A
consistent discovery order keeps analysis reproducible when a repository
contains several applications. Legacy `.guardrailsrc` files are not read as a
compatibility input: silently ignoring one would look like an empty
configuration, so configuration-loading commands stop and direct the project
to `.no-mistakes.yml` instead.

Built-in skip folders such as `fixtures` and `dist` keep generated and sample
files out of analysis. A file in `fixtures` that analyzed code imports is real
code, so the dependency queries follow the import by default: a change to what
it uses reaches the importer, and an export that it uses is not reported as
dead. Imports into tracked build-output folders (`build`, `coverage`, `dist`,
`target`) are not followed unless `filesystem.followBuildOutput: true` is set;
while off, queries that report gaps count skipped imports without reading
those files.

`tests plan`, `tests impact`, `impacted-checks` and the `testImpact` field of
`importers --tests` follow these TS/JS chains. `tests plan` warns about omitted
build-output imports and changes inside skipped output folders. With the
setting enabled, runner-owned tests in those folders can enter the plan
even when no file imports them. `tests impact` omits skipped imports silently. The CLI commands
`effects` and `rsc-callers` do not follow imports into these folders, so their
results can miss calls and callers there.

A change behind a shared fixture can select its tests even across
project boundaries. Explicitly excluded directories stay outside the chain.
Ordinary source targets keep priority over tracked output files. Predicted
emitted JS outputs from a tsconfig with `rootDir` and `outDir` can be added as
virtual nodes even when not yet built or gitignored, while `filesystem.skipDirectories`
still excludes those outputs and their sources.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/discovery.md)
