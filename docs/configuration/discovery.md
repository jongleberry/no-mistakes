# Config Discovery

Configuration discovery determines which settings apply to a project. A
consistent discovery order keeps analysis reproducible when a repository
contains several applications.

Built-in skip folders such as `fixtures` and `dist` keep generated and sample
files out of analysis. A file in `fixtures` that analyzed code imports is real
code, so the dependency queries follow the import by default: a change to what
it uses reaches the importer, and an export that it uses is not reported as
dead. Imports into tracked build-output folders (`build`, `coverage`, `dist`,
`target`) are not followed unless `filesystem.followBuildOutput: true` is set;
while off, queries report the skipped import count instead of reading those
files.

Test plans and the test impact reported by importers follow the same TS/JS
chains. A change behind a shared fixture can select its tests even across
project boundaries. Explicitly excluded directories stay outside the chain.
Ordinary source targets keep priority over tracked output files.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/discovery.md)
