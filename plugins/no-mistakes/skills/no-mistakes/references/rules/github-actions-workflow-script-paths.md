# `github-actions-workflow-script-paths`

<!-- cspell:ignore lastpipe pushd subshell -->

## Why and when

A path-filtered workflow that executes a repository script outside its own
`on.<event>.paths` (or inside `on.<event>.paths-ignore`) will not run when that
script is edited. A broken change to the script then merges without exercising
the workflow that depends on it.

Enable this opt-in rule to verify that every repository script invoked by a
path-filtered workflow falls inside that workflow's path filters. Configure
`options.scriptDirs` with the exact repository-relative script directories to
track; no directory names are hardcoded.

## What it catches

The rule scans direct workflow files under `.github/workflows/*.yml` and
`.github/workflows/*.yaml` that declare `paths` or `paths-ignore` on any
checked event (`push`, `pull_request`, or `pull_request_target`). Workflows
without path filters stay silent.

For each path-filtered workflow, the rule parses every job `run` step with the
shared shell parser and follows local composite actions (`uses: ./...`) up to
four levels deep. A deeper composite, or a shell command nested more than four
levels, is unanalyzable. It collects repository script invocations inside the
configured `scriptDirs`:

- Direct path execution (for example `./scripts/check.sh` or `tools/ci/lint.sh`),
  resolved against workflow, job, and step `working-directory` as well as
  literal `cd` and directory stack commands in the same step. Directory changes
  in a pipeline stay in the pipeline unless the shell runs the last stage in
  the parent shell, as Zsh and KornShell do. Bash does so only when `lastpipe`
  is enabled and job control is off. Only a plain top-level Bash command can
  establish a new option setting. Changes inside short-circuit lists,
  conditional statements, or other compound commands are unanalyzable.
  Unresolved Bash options and explicit job control can also make pipeline
  directory changes unanalyzable. Commands whose directory is still known
  continue to be checked. Quoted variadic arguments such as `"$@"` can
  change shell options. The check follows directory changes inside a brace
  group or a piped `if`, loop (`while`, `until`, `for`), or `case` stage and
  keeps Bash subshell changes local to that subshell.
  It reports an uncertain directory when Bash handles a possible `pushd`
  failure, when a dynamic `dirs` argument can clear the stack, or when it
  cannot prove the target of a stack removal or rotation. In Bash,
  `cd scripts || :` can continue from either directory and produce an advisory.
  With `cd scripts || exit 1`, later commands can run only from `scripts`,
  so the check uses that directory. Substitutions used
  as directory operands run in the directory in effect before the change.
  A relative path after a call to a directory-changing function is unanalyzable.
  A literal folder given to `env -C`, `env --chdir`, `sudo -D`, or
  `sudo --chdir` applies to the command that option starts. A folder known only
  at run time makes its script path unanalyzable.
- Script interpreter and runner invocations (`bash`, `sh`, `zsh`, `dash`, `ash`,
  `ksh`, `source`, `.`, `node`, `tsx`, `ts-node`, `bun`, `deno`, `python`,
  `python3`, `ruby`, `perl`, `pwsh`, `npx`, `pnpx`, `pnpm exec`, `npm exec`,
  `yarn exec`, and `uv run`), plus nested `bash -c` / `sh -c` / `zsh -c` literal
  scripts and `$(...)` / backtick command substitutions (and `<(...)` / `>(...)` process substitutions). The step's `shell`
  takes precedence over the job and workflow defaults. A `-c` script in `"…"`
  whose every expansion sits between escaped quotes, as in
  `sh -c "echo \"$X\" && bash scripts/a.sh"`, counts as literal.
  With an expansion outside those quotes as well, the script is reported as
  dynamic and its written paths are still checked.
- Files that `node`, `tsx` and `ts-node` load besides the script, named by
  `-r`, `--require`, `--import`, `--loader`, `--experimental-loader` or
  `--test-reporter`, as a separate word or after `=`. Node reads the value as a
  module name, so only a path that starts with `.` or `/` is a file; `tsx` or
  `dotenv/config.js` is a package. A value that starts with `$` or a backtick,
  as in `node --import "$HOOK" run.ts`, may name any file, so it is reported as
  dynamic.
- Bun resolves every explicit `build` entrypoint and the first input of `test`, `lint`, `fmt`,
  `run`, `x`, and direct script invocations relative to the step directory,
  combining `working-directory` and literal `cd` changes with any literal
  `--cwd <dir>` or `--cwd=<dir>` override. For example,
  `bun --cwd tools test --bail --only ci/unit.test.ts` checks
  `tools/ci/unit.test.ts`, and `working-directory: tools` with
  `bun run --if-present --cwd=ci run.ts` checks `tools/ci/run.ts`.
  Informational flags (`--version`, `-v`, `--revision`, `--help`, `-h`) and
  inline code (`-e`, `--eval`) before the script input stay silent. In build
  mode `-e` takes an external dependency and `--bytecode` takes no value. A dynamic
  or glob `--cwd` (such as `"$APP"`), an empty `--cwd=`, a supported option
  missing its value (such as a trailing `--config`), or an unsupported option
  before the script input (including `--flag=value`) produces an `unanalyzable`
  diagnostic because the input cannot be proven. After a build entry, an
  unsupported final flag needs no diagnostic. If another word follows, the
  rule reports the uncertainty and keeps earlier entries unless a possible
  later `--cwd` makes their base directory uncertain.

Each resolved script path is evaluated against every checked path-filtered
event on that workflow using ordered gitignore-style glob matching (including
`!` negations on `paths`). GitHub's `?` and `+` quantifiers are not that
matcher, and brace patterns are unsupported. These patterns are unanalyzable.
`paths-ignore` is
exclusion-only, so the remediation tells you to narrow the ignore or switch to
`paths`. When any path-filtered event fails to cover the script, the
rule reports the invocation line (or the `uses:` line for a script run inside a
local composite action) and names the missing event filters.

When a workflow cannot be proven statically—invalid YAML, unreadable bytes,
YAML merge keys or unrecognized `on:` / `paths:` shapes, dynamic `paths`
expressions, unsupported extended globs, GitHub `?` or `+` quantifiers, dynamic
command names, `eval`, dynamic or clustered `bash -c`, dynamic script paths
under `scriptDirs`, dynamic `working-directory`, `cd`, `ts-node --cwd`/`--dir`,
or package-runner directory changes this check cannot model (such as a script
run through `pnpm --filter web exec`), unterminated shell syntax, nesting
past four levels, unreadable local composite actions, a non-string `run` inside
a local composite action, or a nested `./` action that is dynamic or cannot be
resolved—the rule abstains from reporting a pass and records an `unanalyzable`
diagnostic governed by `options.unanalyzable` (default `advise`).

A literal directory prefix still leaves a dynamic script path unanalyzable.
For example, with `scriptDirs: [scripts]`, `node "other/${FILE}.sh"` can
reach `scripts/` if the expansion contains `../scripts/`. The current
fallback also reports expansions such as `${#name}` in that position.

## Options and defaults

`options.scriptDirs` defaults to `[]`, so the rule reports nothing until
configured. Invalid entries (blank strings, absolute paths, backslashes, `..`,
glob wildcards, or duplicates), invalid `include` globs, or unknown
`events` fail at configuration load.

| Option | Default | Behavior |
| --- | --- | --- |
| `scriptDirs` | `[]` | Repository-relative literal script directories (for example `["scripts", "tools/ci"]`). Empty list disables reporting. |
| `include` | `[]` | Optional repo-relative globs narrowing direct workflow files under `.github/workflows/*.{yml,yaml}`. |
| `events` | `[]` | Optional subset of `push`, `pull_request`, `pull_request_target` to check. Empty checks all three when path-filtered. |
| `unanalyzable` | `advise` | Controls diagnostics for unprovable triggers or scripts (`advise`, `report`, or `ignore`). |

```yaml
rules:
  - rule: github-actions-workflow-script-paths
    scope: repository
    options:
      scriptDirs:
        - scripts
        - tools/ci
```

## Valid example

Every script invoked from `scripts/` and `tools/ci/` matches `on.pull_request.paths`.
Commands that only print a path without executing it stay silent:

```yaml
# .github/workflows/ci.yml
name: CI
on:
  pull_request:
    paths:
      - "apps/**"
      - "scripts/**"
      - "tools/ci/**"
jobs:
  verify:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - run: |
          ./scripts/check.sh
          node scripts/verify.mjs
          pnpm exec tsx tools/ci/lint.ts
```

## Counterexample

`on.pull_request.paths` covers only `apps/**`, so editing `scripts/check.sh` or
`tools/ci/lint.ts` does not trigger the workflow:

```yaml
# .github/workflows/ci.yml
name: CI
on:
  pull_request:
    paths:
      - "apps/**"
jobs:
  verify:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - run: |
          ./scripts/check.sh
          pnpm exec tsx tools/ci/lint.ts
```

## Fix

Add the script path or its script directory to every path-filtered event on the
workflow (or remove the exclusion from `paths-ignore`):

```yaml
# .github/workflows/ci.yml
name: CI
on:
  pull_request:
    paths:
      - "apps/**"
      - "scripts/**"
      - "tools/ci/**"
jobs:
  verify:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - run: |
          ./scripts/check.sh
          pnpm exec tsx tools/ci/lint.ts
```

### Bun `--cwd` and unsupported options

- Include the combined directory (`working-directory` plus literal `--cwd`) in
  every path-filtered event's `paths`. Replace a dynamic `--cwd` (such as
  `"$APP"`) with a literal `working-directory` or `--cwd`.
- For an unsupported switch that takes no value, place it last if Bun allows
  it. For an unsupported option with a value, prefer a supported configuration
  file. A trailing value can still look like another build entry.
- Rewrite unsupported options that appear before the script input:
  - Place trailing flags after the positional script input when Bun accepts
    them (for example `bun test scripts/root.ts --max-concurrency 4`).
  - Move options into `bunfig.toml` and pass it with supported `--config` or
    `-c`.
  - Invoke the script directly (using `--` before the script path after
    supported flags when needed, for example
    `bun test --timeout=100 -- tools/ci/unit.test.ts`).

Before:

```yaml
on:
  push:
    paths: ['src/**']
jobs:
  check:
    runs-on: ubuntu-latest
    steps:
      - run: bun --cwd tools test --bail --only ci/unit.test.ts
      - working-directory: tools
        run: bun run --if-present --cwd=ci run.ts
      - run: bun test --max-concurrency 4 scripts/root.ts
      - run: bun build --asset-naming '[name].[ext]' scripts/root.ts
      - run: bun test --unknown-flag tools/ci/unit.test.ts
```

After:

```yaml
on:
  push:
    paths: ['src/**', 'tools/ci/**', 'scripts/**']
jobs:
  check:
    runs-on: ubuntu-latest
    steps:
      - run: bun --cwd tools test --bail --only ci/unit.test.ts
      - working-directory: tools
        run: bun run --if-present --cwd=ci run.ts
      - run: bun test scripts/root.ts --max-concurrency 4
      - run: bun build scripts/root.ts --asset-naming '[name].[ext]'
      - run: bun test --config bunfig.toml tools/ci/unit.test.ts
```

## Suppression

Use a YAML comment on or above the reported invocation or `uses:` line, or at
the top of the workflow file:

- `# no-mistakes-disable-next-line github-actions-workflow-script-paths`
- `# no-mistakes-disable-line github-actions-workflow-script-paths`
- `# no-mistakes-disable-file github-actions-workflow-script-paths`

Directives apply to both uncovered-script findings and `unanalyzable`
advisories.

```yaml
# .github/workflows/ci.yml
steps:
  - run: |
      # no-mistakes-disable-next-line github-actions-workflow-script-paths
      ./scripts/manual-helper.sh
```

## Analysis

### Effort

- Runs at `max` only. Configuring `effort: low` records a warning and runs at
  `max`.

### Unanalyzable inputs

- Invalid YAML, non-UTF-8 bytes, YAML merge or non-string keys in root or `on:`,
  unrecognized `on:` / `paths:` / `paths-ignore:` shapes, dynamic `paths`
  expressions or unsupported extended globs, dynamic commands, `eval`, dynamic
  `bash -c` (including clustered forms such as `bash -ce`), dynamic script paths
  under `scriptDirs` (including an expansion in the middle of a path segment),
  dynamic `working-directory`, `cd -` when the previous directory is unknown,
  `cd` options this check cannot model, package-runner directory flags such as
  `pnpm --dir`, a script that pnpm (`-F`, `--filter`, `--filter-prod`, `-r`,
  `--recursive`) or npm and npx (`-w`, `--workspace`, `-ws`, `--workspaces`)
  runs in workspace packages,
  Bun invocations with an unsupported option before the script input (including
  `--flag=value`) or between a build entry and another word, a supported Bun option missing its value
  (such as `--cwd=` or a trailing `--config`), or a dynamic or glob Bun
  `--cwd`, unquoted shell filename patterns such as `scripts/*.sh`,
  a `cd` inside `if` / `while` / `for` / `case`, a relative path after a call to a directory-changing function, a `run` step whose `shell`
  this check cannot parse, embedded `**` such as `pre**post`, unterminated
  shell syntax, composite or shell nesting past four
  levels, unreadable or malformed local composite actions, jobs that call a
  local reusable workflow (`jobs.<id>.uses: ./...`), and local `uses: ./...`
  paths that leave the repository
  never pass silently; they emit a diagnostic governed by `options.unanalyzable`
  (default `advise`).

## Related rules

- [`github-actions-run-command-policy`](github-actions-run-command-policy.md)
  shares the same workflow shell parser to check command flags and arguments.
- `vitest-ci-path-coverage` checks Vitest
  project globs against path-filter action maps.
- [`github-actions-local-action-checkout`](github-actions-local-action-checkout.md)
  verifies local composite actions are preceded by a covering checkout.

## Invalid UTF-8

Workflow bytes that are not valid UTF-8 cannot be parsed safely and produce an
`unanalyzable` diagnostic on the line of the first invalid byte.
