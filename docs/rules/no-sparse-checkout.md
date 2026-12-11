# `no-sparse-checkout`

## Why and when

Enable this rule when CI must analyze and validate the complete repository.
Sparse Git checkouts can silently omit inputs required by a workflow.

## What it catches

The rule parses Git-visible YAML files under `.github/workflows/**` and
`.github/actions/**` by default. It reports `sparse-checkout` and
`sparse-checkout-cone-mode` only in a `with:` mapping for an
`actions/checkout@…` workflow or composite-action step. Malformed selected YAML
produces a finding. A nonempty `options.include` replaces the default
selection. Common `include` and `exclude` add further rule-path scoping.

## Valid example

```yaml
name: ci
on: push
jobs:
  test:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
        with:
          fetch-depth: 0
```

## Counterexample

```yaml
name: ci
on: push
jobs:
  test:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
        with:
          sparse-checkout: scripts
```

## Related rules

[`github-actions-pinned-hash`](github-actions-pinned-hash.md) and
[`github-actions-job-timeouts`](github-actions-job-timeouts.md) enforce other
workflow reliability constraints.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/no-sparse-checkout.md).
