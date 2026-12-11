# `github-actions-no-required-pr-path-filters`

## Why and when

A workflow that supplies a required pull-request check must start for every
pull request in its required scope. If GitHub skips the workflow because of a
path filter, the required check can stay pending and block the pull request.

## What it catches

In a selected workflow, the rule reports each `paths` or `paths-ignore` key
under `on.pull_request` or `on.pull_request_target`.

## Valid example

The PR trigger starts the workflow for any changed path. The push filter
applies only to push events.

```yaml
on:
  pull_request:
  push:
    paths: ['src/**']
jobs:
  verify:
    runs-on: ubuntu-latest
    steps:
      - run: ./scripts/verify
```

## Counterexample

A pull request that changes only documentation can skip this workflow.

```yaml
on:
  pull_request:
    paths: ['src/**']
jobs:
  verify:
    runs-on: ubuntu-latest
    steps:
      - run: ./scripts/verify
```

## Related rules

[`workflow-topology-policy`](workflow-topology-policy.md)
checks declared jobs and their dependency edges in configured workflows.

[GitHub workflow syntax](https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax#onpushpull_requestpull_request_targetpathspaths-ignore)

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/github-actions-no-required-pr-path-filters.md).
