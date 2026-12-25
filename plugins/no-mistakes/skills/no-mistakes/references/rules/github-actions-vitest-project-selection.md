<!-- cspell:ignore bunx cacheDir dlx elif nameFilters nohup setupFiles testNamePattern unconfigured unjudged -->

# `github-actions-vitest-project-selection`

## Why and when

Use this rule when a GitHub Actions workflow should run a Vitest project as a
whole. A positional file, a positional test name, or `--testNamePattern` runs
a subset and can hide failures in the rest of that project. The CI command
should select the project and leave filtering to Vitest's project config.

The rule is opt-in. Listing it is what turns it on. It is off by default and
is not part of a recommended or strict preset. `options.projects` defaults to
none, and an empty list reports nothing.

## What it catches

The rule reads workflow files directly under `.github/workflows/*.{yml,yaml}`
and composite `action.yml` / `action.yaml` files under `.github/actions/`. A
file is judged only when a configured project lists that path or a glob that
matches it. Other files, including a workflow that selects an unconfigured
project, are silent.

A `$` or a backtick leaves the command unjudged only when it is an unquoted or
double-quoted expansion in a positional, the value of `--project`, or the value
of a flag this rule does not know. Single-quoted literals such as
`'src/$id.test.ts'` are still judged.
A known value flag still counts: `--shard ${{ matrix.shard }}`,
`--shard=${{ matrix.shard }}`, `--shard "$CI_SHARD"`, `--config "$CONFIG"`,
and `--outputFile "$OUT"` do not
hide a positional file on the same command. An unquoted `${{ ... }}` value is
one flag value, including the words before `}}`.

A Vitest invocation is the `vitest` command, including a path whose last
segment is `vitest`, or `vitest` launched by `pnpm`, `npm`, `npx`, `yarn`,
`bun`, or `bunx`. `exec`, `x`, `dlx`, and `run vitest` launch that binary.
`pnpm dlx vitest` and `yarn dlx vitest` do too. After `exec`, `x`, `dlx`,
`npx`, or `bunx`, a later `vitest` token is the command, so
`pnpm exec ./scripts/with-env vitest run --project widgets src/widgets.test.ts`
is judged. Package scripts stay out of scope: `pnpm test` and
`pnpm test -- --project widgets src/widgets.test.ts` are not Vitest, because
the script body is not in the workflow. Leading assignments, the shell words
`if`, `elif`, `then`, `else`, `do`, `while`, and `until`, and the wrappers
`sudo`, `command`, `time`, `nice`, `nohup`, and `env` do not hide the command,
and neither do their options with a value, such as `nice -n 10`,
`env -u CI`, `env --unset=CI`, or `sudo -u ci`. That value is never read as the
command or as a test file. Other wrappers, such as `timeout` or `xargs`, are
not followed.
An invocation inside a plain subshell (`(vitest …)`, `(cd web && vitest …)`)
is read without attaching the closing `)` to the last argument, while quoted
parentheses such as `-t "smoke)"` or `-t '(smoke)'` stay intact. Command
substitutions are kept as single words so `--shard $(echo 1/2)` does not leak
a positional argument, and nested `$(vitest …)` commands are also checked (up
to four levels deep). An invocation on the line of its `case` pattern
(`unit) vitest … ;;`) is read like one on its own line. A pattern such as
`vitest)` is not an invocation.
The rule skips plain text inside here-documents and quoted here-documents,
including when a line opens several; `$( … )` command substitutions inside an
unquoted here-document are still checked.
If a closing delimiter is missing, the rule still checks earlier invocations.
Redirects such as `>test.log`, `2>&1`, `>"$(date +%s).log"`, or
`> >(tee logs/v.log)` and their targets are not arguments, so they are never a
positional file, and flags after them still count; commands inside a command or
process substitution are still checked. Valid Bourne scripts are parsed with
`tree-sitter-bash`, so backslash escapes outside quotes (such as
`--outputFile reports/my\ dir/a.json` or `-t renders\ form`) are removed as Bash
does. Scripts that do not parse as valid Bash fall back to the older scanner,
which keeps backslashes outside line continuations.

A positional test file is a finding for a configured project selected with
`--project` or `--project=<name>`. The same file is a finding when the command
omits `--project`: the workflow is already limited to the projects configured
for it, and the finding names the first of those projects in name order. A
positional test name, `-t`, or `--testNamePattern` is a finding only when that
project's `nameFilters` is `reject`. The default is `allow`, which keeps
non-file name filters silent. When several configured projects are selected, a
file finding names the first and a name finding names the first project whose
`nameFilters` is `reject`.

A positional is a test file when it contains `/`, `\`, `*`, `?`, or `[`, or
when it contains a dot and ends in `.ts`, `.tsx`, `.js`, `.jsx`, `.mjs`,
`.cjs`, `.mts`, `.cts`, `.vue`, `.svelte`, or `.json`. Mode words `run`,
`watch`, `dev`, `related`, `bench`, `list`, and `init` are not positionals.
Known value flags consume their next argument or an inline `--flag=value`.
That includes `--config`, `--dir`, `--root`/`-r`, `--workspace`, `--exclude`,
`--coverage.include`, `--coverage.exclude`, `--coverage.thresholds.*`,
`--cacheDir`, `--setupFiles`, `--changed`, `--shard`, `--outputFile`, and
`--outputFile.<reporter>`. `--root ./apps/web` and
`--coverage.include='src/**'` are not file filters. `--` ends option parsing.
A flag this rule does not know consumes the next token only when that token is
`true`, `false`, or a number, so `--silent false` and
`--coverage.thresholds.lines 80` are not test names. A following file still is.

A flow-style step is reported on the source line that contains the `run`
script.

## Options and defaults

`options.projects` defaults to an empty list. Each entry requires `project`
and a non-empty `workflows` list of repo-relative paths or globs. `nameFilters`
is `allow` or `reject`; the default is `allow`. Duplicate project names, an
empty project name, an empty workflow pattern, an absolute path, a backslash,
or a `..` segment is a configuration error. Unknown option keys are rejected.

```yaml
rules:
  - rule: github-actions-vitest-project-selection
    scope: repository
    options:
      projects:
        - project: widgets
          workflows:
            - .github/workflows/widgets.yml
        - project: items
          workflows:
            - .github/workflows/items.yml
          nameFilters: reject
```

## Valid example

Select the project and leave file selection to that project's Vitest config.
`widgets` is a test name, and this project's `nameFilters` stays at the default
`allow`.

```yaml
# .github/workflows/widgets.yml
name: Widgets
on: push
jobs:
  unit:
    runs-on: ubuntu-latest
    steps:
      - run: pnpm exec vitest run --project widgets
      - run: pnpm exec vitest run --project widgets --reporter=dot
      - run: pnpm exec vitest run --project widgets widgets
```

## Counterexample

A positional file runs one test instead of the whole project:

```yaml
# .github/workflows/widgets.yml
name: Widgets
on: push
jobs:
  unit:
    runs-on: ubuntu-latest
    steps:
      - run: pnpm exec vitest run --project widgets src/widgets.test.ts
```

## Fix

Run the configured project without a positional file argument.

```yaml
# .github/workflows/widgets.yml
name: Widgets
on: push
jobs:
  unit:
    runs-on: ubuntu-latest
    steps:
      - run: pnpm exec vitest run --project widgets
```

For a project with `nameFilters: reject`, also drop positional test names and
`-t` / `--testNamePattern`, or set `nameFilters` to `allow` when a non-file
filter is intentional.

## Analysis

### Effort

- Runs at `max` only. Configuring `effort: low` (on the rule, or as a repository or CLI default) is not an error: `check` records the warning `requested effort low; effective effort max because this rule has no low implementation` and runs the rule at `max`.

### Unanalyzable inputs

When a file selected by a project has invalid YAML, the rule reports the parser location.
A selected file that cannot be read is reported at line 1.
The effective `unanalyzable` policy controls these diagnostics. Use `report`
(the default) for a finding, `advise` for an advisory, or `ignore` to omit it.
Restore read access or fix the YAML syntax so the rule can verify the file. Valid sibling files are
still checked.

A command is left unjudged when a positional, a `--project` value, or an unknown flag value contains an unquoted or double-quoted `$` expansion or backtick; single-quoted literals such as `'src/$id.test.ts'` are still judged. Those inputs are not sent through `options.unanalyzable`. A literal positional file or name on a recognized Vitest command is judged, including when a known value flag such as `--shard` is dynamic.

## Suppression

Use a YAML comment. `no-mistakes-disable-next-line github-actions-vitest-project-selection`
suppresses the next line. `no-mistakes-disable-line github-actions-vitest-project-selection`
suppresses the same line. `no-mistakes-disable-file github-actions-vitest-project-selection`
in the leading comment block suppresses the file.

```yaml
# .github/workflows/widgets.yml
# no-mistakes-disable-next-line github-actions-vitest-project-selection
- run: pnpm exec vitest run --project widgets src/widgets.test.ts
- run: pnpm exec vitest run --project widgets src/items.test.ts # no-mistakes-disable-line github-actions-vitest-project-selection
```

## Related rules

[`github-actions-test-timeout-literals`](github-actions-test-timeout-literals.md)
rejects timeout literals copied into workflow tests.
[`vitest-project-policy`](vitest-project-policy.md) checks Vitest project
config files. This rule checks GitHub Actions commands that narrow a
configured project.
