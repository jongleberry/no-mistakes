<!-- cspell:ignore bunx cacheDir dlx elif nameFilters nohup setupFiles testNamePattern unconfigured unjudged -->

# `github-actions-vitest-project-selection`

## Why and when

Use this rule when a GitHub Actions workflow should run a Vitest project as a
whole. A positional file, a positional test name, or `--testNamePattern` runs
a subset and can hide failures in the rest of that project. The CI command
should select the project and leave filtering to Vitest's project config.

## What it catches

Workflow steps and composite actions can narrow a project run by passing a
file to Vitest. A reporting flag still runs the project, while a positional
file selects only part of it. A test name can also restrict the run when a
project prohibits name filters. Starting Vitest through `nice`, `env`, or `sudo`, with their options,
narrows the project in the same way, and so does an invocation inside a plain
subshell (`(vitest …)`, `(cd web && vitest …)`), inside a command substitution
(`$(vitest …)`), or on the line of its `case` pattern (`unit) vitest … ;;`).
The subshell's closing `)` is not attached to the last argument.
A redirect target such as `>test.log`, `>"$(date +%s).log"`, or
`> >(tee logs/v.log)` is not an argument, so writing output to a file or
process substitution does not narrow the run; commands inside a command or
process substitution are still checked. Valid Bourne scripts are parsed with
`tree-sitter-bash`, so backslash escapes outside quotes (such as
`--outputFile reports/my\ dir/a.json`) are removed as Bash does.

## Valid example

The first two steps run the whole project. This project permits the test
name in the third step.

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

## Related rules

[`github-actions-test-timeout-literals`](github-actions-test-timeout-literals.md)
rejects timeout literals copied into workflow tests.
[`vitest-project-policy`](vitest-project-policy.md) checks Vitest project
config files. This rule checks GitHub Actions commands that narrow a
configured project.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/github-actions-vitest-project-selection.md)
