# `github-actions-cache-setup-policy`

Use this opt-in rule when a package-cache key follows an ordered template and
selected setup actions need tighter step deadlines than other workflow steps.
For example, a pnpm cache namespace can put the runner OS before the
architecture and append the lockfile digest expression.

## Why and when

Reordering key segments changes the cache namespace. Apply the rule when
workflows should reuse the same namespace and setup steps need an explicit
deadline so a stalled install leaves time for the rest of the job.

## What it requires

A cache step that selects a configured path must use the prescribed key
template. Each configured workflow setup action needs a literal deadline
at or below its own cap.

## Valid example

The cache key follows the configured order and the setup action has a two-minute deadline.

```yaml
jobs:
  verify:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/cache@v4
        with:
          path: .cache/widgets
          key: pnpm-${{ runner.os }}-${{ runner.arch }}-${{ hashFiles('widgets.lock') }}
      - uses: pnpm/action-setup@v4
        timeout-minutes: 2
```

## Counterexample and fix

This key reverses the platform fields, and the setup action can take up to
five minutes. Put the OS before the architecture and set the deadline to
three minutes or less.

```yaml
steps:
  - uses: actions/cache@v4
    with:
      path: .cache/widgets
      key: pnpm-${{ runner.arch }}-${{ runner.os }}-${{ hashFiles('widgets.lock') }}
  - uses: pnpm/action-setup@v4
    timeout-minutes: 5
```

## Related rules

- [Action input policy](github-actions-action-input-policy.md) owns exact
  and allowed `with` values.
- [Cache key policy](github-actions-cache-key-policy.md) owns digest
  provenance, expression fragments, forbidden paths, and restore-prefix policy.
- [Action timeout pairs](github-actions-action-timeout-pair.md) own exact
  action timeouts and nested timeout inputs.
- [Step timeouts](github-actions-step-timeouts.md) owns workflow-wide caps.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/github-actions-cache-setup-policy.md).
