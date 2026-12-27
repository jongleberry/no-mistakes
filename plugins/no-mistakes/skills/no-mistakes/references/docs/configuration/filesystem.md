# Filesystem Configuration

`filesystem.skipDirectories` removes directories from discovery unless a rule
target root intentionally preserves them. Entries may be single directory names
(such as `dist`) or repository-relative directory paths (such as
`backend/migrations`). A name entry matches a directory of that name at any
depth; a path entry is anchored at the repository root and matches exactly that
directory tree, so `web/gen` skips `web/gen` but neither `web/generated` nor
`other/web/gen`.

In `check`, filesystem rules, `complexity` and `unique-exports` leave a listed
folder out. To check it with one of them:

- A filesystem rule such as `no-empty-or-comments-only-files` or
  `rust-max-lines-per-file`: give it a project root or `options.roots` that
  names the folder. Its `include` alone does not reopen the folder
  (`forbidden-lint-suppressions` is the exception).
- `complexity` and `unique-exports`, path entry: give the rule a project root in
  the folder, or any `include` that matches the files. An `include` decides for
  itself, so a broad one such as `**/*.ts` keeps the folder; add an `exclude` to
  leave it out.
- `complexity` and `unique-exports`, name entry: write the folder out in
  `include`, as in `web/gen/**`, or name it after a leading `**/`, as in
  `**/gen/**`. A brace or wildcard before the folder does not reopen it.
  `complexity` also checks such a folder when another rule's `include` reopens
  it; add an `exclude` to leave it out.

For `complexity` and `unique-exports`, a name with a trailing slash (`gen/`)
means the same as the name (`gen`), except that `complexity` leaves the folder
out even when only another rule's `include` reopens it. Filesystem rules skip
only a top-level `gen` for `gen/`.

`test-no-unmocked-dynamic-imports` does not follow a dependency into a skipped
folder, unless its project root or `include` names the folder.

Checks that link files, such as `queues` and graph rules such as
`forbidden-dependencies`, still read a folder listed by path, so a producer
there still matches its worker. `tests plan` excludes matching directories from
discovery, resource candidates, and graph construction.

```yaml
filesystem:
  skipDirectories:
    - node_modules
    - dist
  followBuildOutput: false # default; set true to follow build, coverage, dist, target
```

`filesystem.followBuildOutput` (boolean, default `false`) controls whether
dependency and reverse queries (`dependencies`, `dependents`, `related`, `flow`,
`importers`, `exports-of`, `dead-exports`, `call-sites`, and their Node API /
`analyzeProject()` forms) follow imports into tracked build-output folders
(`build`, `coverage`, `dist`, and `target`). Non-boolean values and unknown keys
under `filesystem` fail configuration loading early.

- When `false` (default): imports into tracked files under `build`, `coverage`,
  `dist`, or `target` are not followed, read, or resolved. Queries that report
  gaps use `build-output-imports-skipped`. A plan or target request for
  a skipped test warns even if no import leads to that file.
- When `true`: imports into tracked files under those folders are followed just
  like `fixtures`, unless excluded by `filesystem.skipDirectories`. JavaScript
  and TypeScript tests can enter `tests plan` and `tests targets` directly.
  Vitest 4 removed the default `dist` exclusion. A package requiring an earlier
  version keeps that exclusion, including in `configDefaults.exclude` spreads.
  Unknown versions keep tests eligible. Set `test.exclude: []` to clear defaults.
  Runner-owned tests in output folders stay behind ordinary import targets.
- `fixtures` holds sources rather than build output, so imports into tracked
  `fixtures` files are always followed unless excluded by `skipDirectories`.
- `resolve-check` and `forbidden-dependencies` are unchanged and continue to
  follow these imports regardless of `followBuildOutput`.

For a reverse query against an output file, check `partial` and
`incompleteFiles` before deleting an export. The query can miss readers
outside the import graph even when test discovery includes them.

Filesystem rules build one discovery snapshot and reuse its file inventories
across enabled rules. Most rules use the general Git-visible inventory, which
contains tracked files and visible untracked files. Repository-state rules such
as `banned-paths`, and path-existence checks such as `config-path-references`
and `ast-grep-ignore-freshness`, use the snapshot's tracked-only inventory
inside a Git worktree, including tracked files under source skip directories.
Outside Git, they use the
ignore-aware visible inventory as a fallback.

## Skip source contents

```yaml
filesystem:
  skipFiles: ["public/legacy.js", "assets/**/*.bundle.js"]
  maxFileSize: 1000000
  skipMinified: false
```

- `skipFiles` defaults to an empty list. Match paths relative to the request
  root. A single `*` stays within one directory and `**` crosses directories.
- `maxFileSize` counts bytes in JS, JSX, MJS, CJS, TS, TSX, MTS, CTS, Java, KT and KTS.
  Files exactly at the limit are analyzed. Set it to `0` to disable the limit.
- Set `skipMinified` to `true` to omit `.min.js`, `.min.mjs` and `.min.cjs`
  and JavaScript with fewer than eight newlines in a full first 8 KiB.
  The line test never applies to TypeScript.

Imports still resolve and changes can select tests. Missing evidence can make
a report partial. Check its unreadable files before trusting an empty answer.
Raise the limit, disable minified detection or remove the matching pattern
to analyze the contents.

## Vendored files

Before the first check or graph query, inspect tracked files for third-party
assets such as Swagger UI, jQuery plugins, icon fonts, admin themes and
`*.min.js`. Check that a dedicated folder name is unique across the repository
before excluding it at every depth.

```yaml
filesystem:
  skipDirectories:
    - swagger-ui-5.29.1
```

A directory path targets one tree, but queues and graph checks can still read
it. If a folder name also matches first-party code, or imports and test plans
must keep the path, skip just the contents with a root-relative pattern.

```yaml
filesystem:
  skipFiles:
    - public/swagger-ui/**
    - public/scripts/jquery.min.js
```

Check these symptoms before reporting an analyzer bug.

- A large `parse` time in `check --timings`, even for a SQL rule.
- Routes in `server routes` that come from bundled or minified scripts.
- Repeated “was not judged” or unreadable-source notices naming third-party files.

Compare the same command before and after the exclusion. Inspect incomplete
results for missing first-party evidence. In `import-usages`, check `warnings`
for sources omitted from `files`. In `sql-relations`, check `unresolved` for
the setting that caused a skip. Both commands warn on stderr for automatic
skips and stay quiet for files listed in `skipFiles`. For `effects` and
`rsc-callers`, inspect `incompleteFiles` when `partial` is true.

With complexity enabled and default reporting, an oversized source can change
the exit code of `check` from 0 to 1. List a vendored file in `skipFiles`
to exclude it from that rule. For a first-party file, raise `maxFileSize`
or set it to `0` to restore analysis.

The 1 MB JS/TS limit leaves small
bundles eligible. Enable `filesystem.skipMinified` only when the project can
also omit minified first-party JavaScript. Use `valueFlowExclude` when a
check still needs imports from an expensive file.
