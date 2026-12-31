# Config Discovery

Discovery order:

1. `--config <path>` when provided.
2. `.no-mistakes.{yaml,yml,json,jsonc}` under `--root`, merged with an
   optional `.no-mistakes/` section directory when that directory exists.
3. Empty default config.

Discovery does not walk parent directories and does not read other config stems.
A `.guardrailsrc.yaml`, `.guardrailsrc.yml`, `.guardrailsrc.json`, or
`.guardrailsrc.jsonc` under `--root` is stale configuration, not an empty
configuration. When no `.no-mistakes` primary file is selected, a command that
loads configuration stops with exit 2 and names the legacy file. Move its
settings to `.no-mistakes.yml`; the file is not converted. A selected modern
configuration takes precedence when the legacy file is still present. Passing
either `.guardrailsrc.<ext>` or `guardrailsrc.<ext>` explicitly as `--config`
rejects the file for the same reason.

The `.no-mistakes/` directory splits top-level sections: for example,
`.no-mistakes/rules/db.yml` contributes to `rules`, without an outer `rules:`
key. Subdirectories only organize files. Root configuration is processed
first; fragments follow in sorted relative-path order, with each file's list
order preserved. Maps deep-merge and lists concatenate. Top-level scalar
settings stay in the root file. Repeated scalar keys, type mismatches, and
duplicate named entries in a list section across fragments are errors naming
their source files. Existing single-file duplicate validation remains in
force. Unknown section directories, unsupported extensions, and config files
directly inside `.no-mistakes/` are errors. Dotfiles and Markdown files in
section directories are ignored. Discovery reserves
`.no-mistakes/postgres-locks.json` for the default version 2 JSON Lines
[PostgreSQL lock inventory baseline](../../rules/postgres-lock-inventory.md).
Fragment paths resolve from the repository root.

An explicit `--config <path>` selects one file only and does not include
`.no-mistakes/` fragments.

Fragment discovery uses the same Git-visible inventory as other automatic
configuration. Ensure each fragment is tracked or otherwise visible to Git;
ignored, untracked fragments do not contribute to the merged config.

If multiple files with the same discovered stem exist under `--root`, loading
fails so agents do not guess which config is authoritative.

Loading rejects unknown keys in the root document, filesystem settings,
projects and their queue, tRPC, and rewrite settings, the queue and effect
registries, per-rule test targets, and the CI and validation command settings.
Use mappings for named settings and quote a YAML path or option name when it
looks like a boolean or number. Configured project route, queue wait, tRPC
router, and validation command globs are checked at load. Rules that target
a project must use a name declared under `projects`. The CLI reports invalid
configurations with exit code 2 before analysis. A key written twice in
one mapping is an error in YAML, JSON, and JSONC. Existing files may retain
the historical top-level `version: 2` and `ignoreRoutes` keys. Configure
route exclusions in `tests.playwright.ignoreRoutes`.

The same [rule effort policy](README.md) applies to options in a fragment or
an explicitly selected configuration file.

## Git visibility

Automatic file discovery uses Git's visible file set: tracked files plus
untracked files not excluded by `.gitignore`, `.git/info/exclude`, or global
Git excludes. Tracked files remain visible even when they match an ignore
pattern. The request snapshot also retains a tracked-only view for
repository-state rules such as `banned-paths`; that view contains files present
in both the Git index and working tree, including tracked files that now match
an ignore pattern, but excludes all untracked files. Both views come from the
same `git ls-files -z -t --stage --cached --others --deleted --exclude-standard`
command and are reused throughout the request.

Tracked regular files (index mode `100644`/`100755`) tagged `H` are classified
from that index mode without a worktree `lstat`. An unstaged replacement of a
tracked file by a symlink is therefore still treated as a regular file. Missing
worktree paths are omitted from the `--deleted` `R` records rather than by
running `lstat` on every tracked file. Skip-worktree (`S`) and unmerged (`M`)
entries, including sparse-checkout files, still consult worktree metadata
because `--deleted` does not emit `R` for skip-worktree paths and unmerged
stages can disagree. Tracked symlinks (`120000`) and untracked files also
consult worktree metadata, including the lexical type of an unstaged
symlink-to-file replacement. Untracked (`?`) records keep their literal path;
stage fields are parsed only for index record tags.

Outside a Git checkout, `.gitignore` and `.ignore` files are still applied by
the fallback walker. Because there is no Git index, rules that normally use the
tracked-only view use this ignore-aware visible set instead.

The [`shellcheck-runner`](../../rules/shellcheck-runner.md) rule can opt into this
view with `trackedOnly: true`. Its default remains the visible-file set; the
tracked-only option also applies to explicit `shellFiles` paths.

Source, dependency-graph, and test discovery derive narrower views from that
inventory and prune built-in source skip directories such as `fixtures`,
`build`, `dist`, and `target`. Repository-state policies such as a
repository-scoped `banned-paths` rule, and path-existence checks such as
`config-path-references` and `ast-grep-ignore-freshness`, consume the repository
inventory instead, so putting
a tracked artifact below a source skip directory does not exempt it from the
policy or make a required config path look missing.

### Imported files in built-in skip directories

`dependencies`, `dependents`, `related`, `flow`, `importers`, `exports-of`,
`dead-exports` and `call-sites`, their Node API functions and their
`analyzeProject` reports always add a tracked TS/JS file in `fixtures` when an
analyzed file imports it, and then the files that one imports. Tracked TS/JS
files in the build-output folders (`build`, `coverage`, `dist`, `target`) are
added only when `filesystem.followBuildOutput: true` is set; with the default
`false`, those imports are neither followed nor read, and queries that report
gaps emit `build-output-imports-skipped` without changing exit codes. A
reverse query targeting an output file can also be partial when unread
output files may reference it. An import keeps its target in an analyzed file
when it has one. They never add a file that nothing analyzed imports, that
`filesystem.skipDirectories` excludes (by name or by path), that Git ignores, or
that is under `node_modules`, `.git` or `.next`. To keep such a folder out, list
it in `skipDirectories`.

Exception: when a tsconfig explicitly declares or inherits both `rootDir` and
`outDir` (without `noEmit` or `emitDeclarationOnly`), its predicted emitted JS
outputs can be added as virtual nodes so tests and consumers importing not yet built
or gitignored build outputs resolve back to their source via `emitted-output`.
Tracked outputs remain real files (and still obey `filesystem.followBuildOutput`
for following their own imports and emitting `build-output-imports-skipped`).
`filesystem.skipDirectories` still excludes emitted outputs and their sources.

`tests plan`, `tests impact`, `impacted-checks` and `importers --tests` follow
these imports transitively, including in configured projects. The runner catalog determines `testImpact`.
The ordinary query catalog still determines `directImporters` with either flag
setting. With `filesystem.followBuildOutput: true`, `tests plan` and `tests
targets` also discover JS/TS tests that the runner includes in these folders.
With the default setting, `tests plan` warns about omitted imports and
changes inside these folders.
`tests impact` omits them silently. The CLI commands `effects` and `rsc-callers`
do not follow these imports, so check these folders for missing callers.
An `import.meta.glob` alone adds no file from these folders. Imported non-TS/JS
assets and other languages remain outside this behavior. Standalone
`symbols --mode signature-impact` already lists callers in skipped folders,
imported or not; the `analyzeProject()` `symbols` report with
`mode: "signature-impact"` uses the ordinary graph and omits them.
`resolveCheckDependencies` drops skipped-folder files from the referenced
`dependencies` closure.

`check` keeps its own file set, which can hold these folders. For a
`tsconfig.json` `paths` entry that lists a `dist` target before a `src` target,
both tracked, `check` and `resolve-check` pick `dist` and the queries above keep
`src`.

Explicit paths supplied through CLI flags or configuration remain authoritative
and may name an ignored file. This exception applies to explicit configuration,
not to automatically discovered source, test, workflow, or runner-config files.

Check and graph file views stay readable file targets. Path-existence extractors
such as `finite-set-consistency` `path-regex-capture` use the snapshot
inventory's lexical path entries, so directory-target and broken symlinks can
match by path without becoming source or graph files.
