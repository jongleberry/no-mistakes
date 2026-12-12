# `workflow-topology-policy`

Declarative GitHub Actions topology assertions over the graph produced by
`ciTopology()` / `createWorkflowTopologyIndex()`. Configure inventory,
required and forbidden jobs and `needs` edges, artifact edges, exact
fan-in, reusable-workflow callers, step order, unlocked-workflow
reasons, secret-name declarations, the intended behavior of each
`concurrency:` block, shared concurrency groups, and forbidden trigger activity
types.

The following block is an extended reference of secret inventory and unlocked
workflows. The Options example above is the one Valid and Counterexample
execute.

For secret names, this workflow-level use is undeclared unless `DEPLOY_TOKEN`
is listed in the repository inventory. Whether top-level `env` is evaluated
with each job's `environment` secrets is not verified, so the undeclared
finding stays and that environment name is not reported unused.

```yaml
env:
  DEPLOY_TOKEN: "${{ secrets.DEPLOY_TOKEN }}"
```

`jobInventory`, `exactCallerJobs`, and `unlockedWorkflowReasons` are
checked only when those maps are non-empty so a rule can assert a single
edge without listing every workflow.

Counterexample: `test` does not `needs: lint`, or a required step is
missing.

```yaml
jobs:
  lint:
    runs-on: ubuntu-slim
    steps:
      - run: pnpm lint
  test:
    runs-on: ubuntu-slim
    steps:
      - run: pnpm test
```

## Why and when

Use this rule when CI's job, artifact, reusable-workflow, and step ordering are
part of the delivery contract and should be checked as a graph. Ban explicit
trigger activity types when they would create unwanted workflow runs.

## What it catches/requires

Configured inventory and assertions must match workflow topology: required or
forbidden edges, exact fan-in, artifacts, callers, step order, declared secret
names, documented unlocked workflows, concurrency intent, shared groups, and
forbidden explicit trigger activity types.

## Valid example

```yaml
# .github/workflows/ci.yml
name: ci
on: push
jobs:
  lint:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
  test:
    needs: lint
    runs-on: ubuntu-latest
    steps:
      - run: pnpm test
```

## Counterexample

```yaml
# .github/workflows/ci.yml
name: ci
on: push
jobs:
  lint:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
  test:
    runs-on: ubuntu-latest
    steps:
      - run: pnpm test
```

## Limitations

A workflow file that contains a YAML tag, or more than one YAML document,
has no source map. A forbidden-event finding in a tagged file is reported
on line 1. A multi-document file is not one workflow, so its events are
not reported.

The topology parser expands source-classified plain YAML 1.1 merge keys
before reading triggers, concurrency, jobs, and steps. Source-classified
quoted `"<<"` keys remain literal. An invalid merge value is reported as a
malformed workflow. A decoded `<<` key the parser cannot match to its
source location leaves that mapping incomplete. The rule follows
`options.unanalyzable` for the merge and still checks explicit events, jobs,
and other policy inputs the merge cannot change. For example, a job merge
can supply a missing `steps` key, but an explicit `steps` list takes
precedence and is still checked. Write the merged keys explicitly to
restore analysis.

This expansion is an offline analysis convention. GitHub Actions supports
anchors and aliases under YAML 1.2. Use an alias for a whole mapping or
write explicit keys in workflows that GitHub runs.

When `forbidReusableWorkflowConcurrency` is `true`, every malformed-workflow
diagnostic is reported as a check failure, even for a file that is not a
`workflow_call` workflow. A file that cannot be parsed cannot be shown to be
non-reusable, so this over-inclusion is intended: it favors recall over a
missed reusable workflow. Repair the YAML, or exclude the file from
`ci.workflowDirs`, to clear it. A file with more than one YAML document is
malformed in this sense, so its concurrency is not read.

A directory symlink is not followed. `uses: ./actions/link`, where
`actions/link` is a symlink to `actions/real` and the undeclared secret exists
only in `actions/real/action.yml`, is not a finding.

Local `uses` paths collapse `.`, empty segments, and in-repo `..` before the
action file is resolved. `uses: ./.github/actions/../actions/deploy` is
`.github/actions/deploy`. A normalized path that is `..` or starts with `../`
leaves the repository and is not a local action, so its secrets are not
inventoried. A directory whose name only begins with `..`, such as
`..actions`, stays inside the repository.

## Related rules

[`tsconfig-gate-coverage`](tsconfig-gate-coverage.md) checks typecheck gates;
[`vitest-ci-path-coverage`](vitest-ci-path-coverage.md) checks test path filters.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/workflow-topology-policy.md).
