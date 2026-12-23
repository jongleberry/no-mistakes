# Changed-file checks

The `checks` block configures the generic validation commands that
[`no-mistakes impacted-checks`](../cli/impacted-checks.md) emits in addition to
test commands derived from the test-plan engine.

```yaml
checks:
  commands:
    - name: eslint
      include: ["src/**/*.ts", "src/**/*.tsx"]
      exclude: ["src/**/*.test.ts"]
      command: ["pnpm", "exec", "eslint"]
      fileArgs: append
    - name: tsc
      include: ["**/*.ts"]
      command: ["pnpm", "exec", "tsc", "--noEmit"]
      fileArgs: none
    - name: repository-policy
      always: true
      command: ["pnpm", "run", "repo-policy"]
      fileArgs: none
```

| Key | Default | Description |
| --- | --- | --- |
| `name` | `""` | Stable identifier used for reporting and dedupe. |
| `include` | `[]` | File globs (relative to root) that trigger the command directly. |
| `exclude` | `[]` | File globs that suppress the command. |
| `entrypoints` | `[]` | Repo-relative file paths or globs whose transitive code/resource dependencies trigger the command (excluding `vitest-setup` and workflow edges). |
| `taskInputs` | `[]` | Opt-in Turborepo (`turbo.json`) or Nx (`nx.json`, `project.json`) task input references that trigger the command when a changed file matches their resolved inputs. |
| `command` | `[]` | Command tokens, e.g. `[pnpm, exec, eslint]`. |
| `fileArgs` | `append` | `append` adds each matched file as a trailing argument; `none` runs the command once regardless of which files matched. |
| `always` | `false` | Run a whole-project command even with no changed files. It requires `fileArgs: none` and empty `include`, `exclude`, `entrypoints`, and `taskInputs` lists. |
| `supersedes` | `[]` | Other selected commands covered by this command. Both entries use `fileArgs: none`. |

A command is emitted when at least one changed file matches `include`, matches
a configured `taskInputs` entry, or reaches an `entrypoints` path or glob
through the dependency graph and is not excluded, unless it sets `always: true`.
Always commands receive the normalized changed-file list in their result
metadata, including an empty list.

### Opt-in Turbo and Nx `taskInputs`

`taskInputs` is disabled by default; `no-mistakes` never reads `turbo.json`,
`nx.json`, or `project.json` unless a command explicitly configures it. Each
entry specifies either `turbo` or `nx`:

```yaml
checks:
  commands:
    - name: web-lint
      command: ["pnpm", "--filter", "web", "lint"]
      fileArgs: none
      taskInputs:
        - turbo:
            config: turbo.json            # optional, default: turbo.json
            task: lint                    # required: tasks.<task> or <package>#<task>
            package: web                  # optional: enables <package>#<task> lookup
            projectRoot: apps/web         # optional: base for project-local inputs and $TURBO_DEFAULT$
            packageConfig: apps/web/turbo.json # optional: package turbo.json (supports $TURBO_EXTENDS$)
    - name: api-build
      command: ["pnpm", "nx", "run", "api:build"]
      fileArgs: none
      taskInputs:
        - nx:
            config: nx.json               # optional, default: nx.json
            project: apps/api/project.json # optional: project.json path
            target: build                 # required: targets.<target> or targetDefaults.<target>
            projectRoot: apps/api         # optional: defaults to project.json root or parent dir
```

#### How task input globs match

Both tools: `*` and `?` stay within one path segment, `**` crosses segments
(`**/x` also matches `x` at the base), `{a,b}` and `[ab]` work, dotfiles match
like other files, `!` exclusions apply whatever their order, and an input with
no wildcard names a file or a directory with everything under it.

Turbo globs are read with `wax`, the parser Turbo uses, relative to
`projectRoot`:

- Without `$TURBO_DEFAULT$`, an exclusion also excludes everything under what it
  matches (`!src/*` drops all of `src/`), and `**.ts` is read as `**/*.ts`.
- With `$TURBO_DEFAULT$`, Turbo applies an exclusion as written to the project's
  files: `!src/*` drops only the files directly in `src/`, and `!src` or `!src/`
  drops nothing. Write `!src/**`.
- `package.json`, `turbo.json` and `turbo.jsonc` in the project are always
  inputs. An exclusion that names them warns.
- Omitted or empty `inputs` means every file in the project. Exclusions alone
  select nothing but those package files.
- `$TURBO_EXTENDS$` with no parent `inputs` to extend is read as
  `$TURBO_DEFAULT$`.
- With `packageConfig`, a task without `inputs` inherits the root task's, and
  `"extends": false` inherits nothing. If the file `extends` anything besides
  `//`, or `extends` is not a list, every file is selected unless the task has
  `"extends": false` or its own `inputs` without `$TURBO_EXTENDS$`: other
  packages' `turbo.json` files are not read.
- `{1..3}` is the text `1..3`, and `$`, `<...>` and `(?i)` are wildcards or
  flags, as in Turbo. These do not warn.
- Turbo rejects, and these warn: `!(...)`, `*(...)`, `@(...)`, `+(...)`,
  `[[:alpha:]]`, `{,a}`, unescaped `(`, `)` or `,` (outside braces), a
  repetition with `:`, and with `$TURBO_DEFAULT$` an exclusion with `**` inside
  a segment (`!**.ts`).

Nx:

- `{projectRoot}` and `{workspaceRoot}` filesets are matched apart: an exclusion
  in one does not remove files the other selects.
- A group of exclusions alone selects every other file in its scope.
- `{projectName}` is the `name` in `project.json`. Without one, an inclusion
  matches any name, an exclusion is ignored, and both warn.
- `default` with no definition is `{projectRoot}/**/*`.
- `@(a|b)`, `+(a|b)`, `?(a)` and `(a|b)` work, each matching once, as in Nx's
  default spec-file exclusion. A segment holding one is a pattern, so it never
  stands for a directory's contents.
- `!(...)`, `*(...)`, `{1..3}` and `[[:alpha:]]` are valid in Nx but are not
  evaluated: these warn.

What happens to an entry that cannot be read exactly. Each case warns
(`task-input-unanalyzable`):

| Entry | Inclusion | Exclusion |
| --- | --- | --- |
| A glob the tool rejects or that is not evaluated | Every file under its leading literal directories | Ignored |
| Turbo: a rejected path without wildcards, such as `(marketing)` or `a,b.ts` | Read as that path (no warning with `$TURBO_DEFAULT$`, where Turbo hashes it) | Ignored |
| Unknown `$TURBO_*` token, Turbo path starting with `/` | Every file | Ignored |
| Nx string that is no named input and starts with neither token | Every file | Ignored |
| Nx `.` or `..` segment | Resolved | Ignored |
| Turbo input object, or a package config that `extends` another package | Every file | - |
| `""` or a lone `!` | Skipped. In Turbo task `inputs`, `""` is every package file, as Turbo reads it | Skipped |
| Surrounding whitespace | Trimmed | Ignored |

To fix a warning, rewrite the entry with `*`, `**`, `{a,b}` or `[ab]` under the
tool's tokens.

#### Nx inputs from other projects

`^name`, `^{projectRoot}/…`, `^{workspaceRoot}/…`, `{ "fileset" | "input": …,
"dependencies": true }` and `{ "input": …, "projects": … }` are followed. A
target with no `inputs` also hashes `^default`, as in Nx.

- `^` and `"dependencies": true` read every direct and transitive dependency of
  the referenced project, never the project itself.
- Dependencies come from `package.json` dependencies of every kind that name a
  workspace package (by any version, or by `workspace:`, `file:` or `link:`) and
  from `implicitDependencies`, including `*`, globs and `!name`. A plain `ui`
  there also names `@scope/ui`.
- Projects are each `project.json`, and each `package.json` beside one, in a
  package-manager workspace, or (at the root) with an `nx` key. With a
  `lerna.json`, every `package.json` counts.
- A named input is read in the project it applies to: that project's
  `namedInputs` over `nx.json`'s. The referencing project's do not apply.
- `projects` takes a name or a list: names, globs, `*`, `tag:`, `directory:`,
  `name:` and `!` exclusions, applied in order, plus the older `"self"` and
  `"dependencies"`. With `"dependencies": true` their dependencies are read.
- Set `project` (or `projectRoot`) on the task input: without both, `^` has no
  project to start from and every file is selected, even when the repository
  root is a project. `projectRoot: .` or the root's `project.json` names it.

Nx also infers dependencies from source imports, which `taskInputs` never
follows. Where `nx.json` or the root `package.json` turns that analysis on, and
an input reads dependency projects without already selecting every file, a
warning says the selection can be incomplete. Either declare the dependencies in
`implicitDependencies` or `package.json`, or add the project's source files to
the same check's `entrypoints`, which follows imports:

```yaml
checks:
  commands:
    - name: web-build
      command: ["pnpm", "nx", "run", "web:build"]
      fileArgs: none
      entrypoints: ["apps/web/src/**"]
      taskInputs:
        - nx: { project: apps/web/project.json, target: build }
```

A change then selects the check when it matches the task inputs or when a file
under `entrypoints` imports it, directly or through other files, including with
`import type` and a literal `import()`. The warning stays, since it describes
`taskInputs` alone. Two limits:

- `entrypoints` follows the imports that exist. A library file that nothing
  imports does not select the check, although Nx would run the task again.
- Path aliases are read from `tsconfig.json`. When they live in
  `tsconfig.base.json`, pass `--tsconfig tsconfig.base.json`; without it the
  check is not selected, and no warning says why.

Every file is selected, with a warning, when a dependency, a project pattern or
a named input cannot be resolved, the configuration of a project that is read
cannot be, or Nx would reject the entry (such as `^` inside a named input). A
tag, glob or partial name also selects every file when some project's tags,
name or directory cannot be read, since it may match that project too. An
exclusion that cannot be judged keeps the project in and warns. A `projects` list that
picks no project selects nothing and warns, as Nx hashes nothing for it.

#### What is read

Turbo resolves `globalDependencies` and `tasks.<task>.inputs` (including
`$TURBO_DEFAULT$`, `$TURBO_ROOT$/...`, `$TURBO_EXTENDS$`, and `!` exclusions).
Nx resolves `namedInputs` (merged from `nx.json` and `project.json`),
`targetDefaults`, and `project.json` `targets.<target>.inputs` (including
`{workspaceRoot}`, `{projectRoot}`, `{ "fileset": "..." }`, `{ "input": "..." }`,
`{ "json": "..." }`, and `!` exclusions).
Missing or malformed config files, missing tasks/targets, cyclic `namedInputs`,
and unsupported entries (such as `env`/`runtime`
input objects, which name no file) emit `task-input-unanalyzable` warnings
instead of being skipped silently.
Use `entrypoints` for custom verification shards or non-test runner scripts that
should run whenever any imported module or tracked resource changes:

```yaml
checks:
  commands:
    - name: explain-shard-a
      entrypoints: ["scripts/explain/shard-a.mts"]
      include: ["db/migrations/**"]
      command: ["node", "scripts/explain/run.mts", "--shard", "a"]
      fileArgs: none
```
Use `fileArgs: none` for whole-project checks (typecheck, format-check) and
`fileArgs: append` for per-file linters.
Every `command` must start with a non-blank executable token.

When both a superseding command and a covered command are selected, the plan
retains the superseding command with both sets of changed files. This applies
to commands selected through `always: true`, including an empty change list.
Both command names must be unique in the configuration. Each covered entry
omits `supersedes` and has one superseding entry. Identical commands run once
with the name of the first configured entry that covers another selected check.
If a framework selects those command arguments, the report keeps `kind: test`.

For Oxlint, declaration files need to match the configured globs too. Use the
same script as CI when configuration changes or deleted files should revalidate
the whole lint scope:

```yaml
checks:
  commands:
    - name: oxlint
      include:
        - "packages/**/*.{js,cjs,mjs,jsx,ts,cts,mts,tsx}"
        - "vitest.config.js"
        - ".oxlintrc.json"
        - "package.json"
        - "pnpm-lock.yaml"
      command: ["pnpm", "run", "lint:js"]
      fileArgs: none
```

The `ts` glob also matches `.d.ts`. `fileArgs: none` avoids passing configuration
files to a per-file linter and retains the command when a matched file is
deleted. Configure formatting, spelling, and other validators separately using
their actual input scopes and configuration paths. `impacted-checks` does not
discover generic commands from package scripts or CI workflows.
