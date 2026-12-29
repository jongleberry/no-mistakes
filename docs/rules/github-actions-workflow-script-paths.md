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
- Script interpreter and runner invocations (`bash`, `sh`, `zsh`, `dash`, `ash`,
  `ksh`, `source`, `.`, `node`, `tsx`, `ts-node`, `bun`, `deno`, `python`,
  `python3`, `ruby`, `perl`, `pwsh`, `npx`, `pnpx`, `pnpm exec`, `npm exec`,
  `yarn exec`, and `uv run`), plus nested `bash -c` / `sh -c` / `zsh -c` literal
  scripts and `$(...)` / backtick command substitutions (and `<(...)` / `>(...)` process substitutions). The step's `shell`
  takes precedence over the job and workflow defaults.
- The modules and loaders that `node`, `tsx` and `ts-node` preload from the
  repository: editing one changes what the step runs.
- Bun resolves every explicit `build` entrypoint and the first input of `test`, `lint`, `fmt` and
  `run` relative to the step directory, including any literal `--cwd` override.
  For example, `bun --cwd app build --compile scripts/main.ts` checks
  `app/scripts/main.ts`. An unknown option before the input makes the invocation
  unanalyzable because the option may consume the next word. After a build
  entry, an unknown final flag leaves the known entries intact. If more words
  follow, the rule reports the uncertainty and checks only earlier entries.
  A possible later `--cwd` makes even those paths uncertain.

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
under `scriptDirs`, dynamic `working-directory`, `cd`, a relative path after a call to a directory-changing function, `ts-node --cwd`/`--dir`,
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

## Related rules

- [`github-actions-run-command-policy`](github-actions-run-command-policy.md)
  shares the same workflow shell parser to check command flags and arguments.
- [`vitest-ci-path-coverage`](vitest-ci-path-coverage.md) checks Vitest
  project globs against path-filter action maps.
- [`github-actions-local-action-checkout`](github-actions-local-action-checkout.md)
  verifies local composite actions are preceded by a covering checkout.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/github-actions-workflow-script-paths.md).
