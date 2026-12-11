# `github-actions-local-action-checkout`

## Why and when

Local actions run from the runner workspace. Enable this rule to catch a job
that uses a repository action before checking out the repository containing it.
Checking out in another job does not prepare this job's workspace.

## What it catches

The rule checks ordered job steps in selected direct `.github/workflows/*.yml`
and `.github/workflows/*.yaml` files. Each local `uses: ./path` needs a preceding
unconditional root checkout of the current repository that covers that path.
Readiness is tracked separately for each action path and resets for each job.
A later checkout cannot satisfy an earlier use.

A checkout uses `actions/checkout@...`. Its `with.path` must be absent, `.`, or
`./`; its `with.repository` must be absent or exactly `${{ github.repository }}`.
A missing `sparse-checkout` covers every local action. Otherwise, a literal
directory prefix must cover the action path: `.github/actions` covers
`.github/actions/setup`, but `.github/other` does not. Expressions and patterns
do not establish directory coverage. A sparse list containing any negated entry
(`!path`) cannot establish coverage, even if another entry is a literal ancestor;
use a positive directory list so coverage is statically provable.

An unconditional root checkout invalidates readiness for every local action
path if `with.repository` names another repository or does not identify the
current repository statically. This includes a different expression or an
explicit null. [Readiness tracking](https://github.com/jongleberry/no-mistakes/blob/cc505a7c1e9c3cb6ad6d69cce53633b67d0c999e/crates/no-mistakes/src/codebase/rules/github_actions_local_action_checkout/scan.rs#L53-L63) and [repository selection](https://github.com/jongleberry/no-mistakes/blob/cc505a7c1e9c3cb6ad6d69cce53633b67d0c999e/crates/no-mistakes/src/codebase/rules/github_actions_local_action_checkout/scan.rs#L84-L89).
Conditional checkouts, checkouts into another directory, and self checkouts
that do not cover an action path leave that path's previous state unchanged.
A conditional self checkout therefore cannot prepare a previously unprepared
local action.

## Valid example

```yaml
jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: ./.github/actions/setup
```

## Counterexample

```yaml
jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - uses: ./.github/actions/setup
      - uses: actions/checkout@v4
```

## Related rules

[`github-actions-checkout-credentials`](github-actions-checkout-credentials.md)
checks credential persistence. [`github-actions-pinned-hash`](github-actions-pinned-hash.md)
checks immutable action references; enable it separately to require checkout pins.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/github-actions-local-action-checkout.md).
