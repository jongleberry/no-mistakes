<!-- cspell:ignore redocly -->
# Generated sources

Declared `generatedSources` entries tell the dependency graph which input files
a code generator reads and which files it writes, without parsing generator
configuration files such as `redocly.yaml` or `buf.gen.yaml`.

When an input changes, `dependents` and `tests plan` follow the declared
`generated-source` edge from the input through the generated output to its
downstream importers and tests. When a declared output is Git-ignored or has not
been generated yet on a fresh checkout, visible files whose unresolved imports
resolve to a path matching `outputs` link directly to the matching `inputs` so
`dependents`, `tests plan`, and `check` (`forbidden-dependencies`) still reach
downstream consumers, tests, and forbidden generator inputs, and `resolve-check`
reports matching Git-ignored imports as `ignored` instead of `unresolved`. `dead-exports` marks exports in declared generated outputs—and in
files carrying a recognized generator header marker—as `generated: true` while
keeping the same `anyDead` flag and exit status, so callers know to edit the
generator inputs and regenerate instead of editing generated output.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/generated-sources.md)
