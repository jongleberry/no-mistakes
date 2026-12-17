# `github-actions-step-timeouts`

## Why and when

Use this rule when a job timeout is too broad to expose a stalled checkout,
download, or command promptly. GitHub supports `timeout-minutes` on workflow
`run` and `uses` steps, with a 360-minute maximum.

## What it requires

Every authored executable step under `jobs.<job_id>.steps` must set a positive
integer YAML numeric scalar for `timeout-minutes`. This includes blocking `wait` and
`wait-all` steps as well as `run` and `uses`. GitHub Actions rejects quoted
numbers. Missing values, zero, negative values, booleans, expressions, and
values above the cap are findings.
The rule scans `.github/workflows/**/*.yml` and `*.yaml` by default. It skips
jobs that call reusable workflows, which have no `steps`, and it does not scan
composite action metadata, where step `timeout-minutes` is unsupported.
Executable children of a workflow `parallel` group are checked recursively.
Metadata-only steps without `run`, `uses`, `wait`, or `wait-all` are outside the
rule's scope.

## Valid example

```yaml
jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
        timeout-minutes: 2
      - run: pnpm test
        timeout-minutes: 10
```

## Counterexample

The checkout below can hang until the job deadline:

```yaml
jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
```

## Related rules

[`github-actions-job-timeouts`](github-actions-job-timeouts.md) bounds the
containing job separately.

Unused exception entries are not findings of this rule. They are reported as
`unused-allow-entry` under `reportUnusedAllowEntries` when complete evidence in
the checked scope proves that an entry suppressed no finding. Partial or
unanalyzable evidence defers that audit instead of guessing.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/github-actions-step-timeouts.md).
