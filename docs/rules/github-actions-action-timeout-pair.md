# `github-actions-action-timeout-pair`

## Why and when

Use this rule when an action's outer workflow timeout and its native timeout
must fail together. It prevents a local wrapper or third-party action from
outliving the step that owns it, and lets an action's own deadline trigger
cleanup before GitHub cancels the step.

## What it requires

Matching workflow `uses:` steps must satisfy any configured exact
`stepTimeoutMinutes` with a literal step-level `timeout-minutes`. Direct
third-party matches (entries ending in `@`, not local `./` paths) must also
satisfy any configured exact `nestedInput` and `nestedTimeoutSeconds` with a
bare numeric literal.

Composite-action steps cannot express `timeout-minutes`, so matching calls
belong in the workflow or inside a configured local wrapper that forwards the
nested input. With `forbidNestedInComposite: true` (the default), matching
`uses:` calls inside any composite that is not itself the configured local
wrapper path are forbidden. Direct third-party calls inside the local wrapper
still require any configured exact `nestedInput` and `nestedTimeoutSeconds`.

With `nestedBelowStepTimeout: true`, a matching direct third-party workflow
step's finite, nonnegative `with[nestedInput]` number in seconds must be
strictly less than its literal step-level `timeout-minutes` multiplied by 60.
Only step-level `timeout-minutes` is checked; a job-level `timeout-minutes` is
not considered. Both exact-value options (`stepTimeoutMinutes` and
`nestedTimeoutSeconds`) can be omitted when only the relative comparison is
needed; when set, exact-value findings are always emitted regardless of
`nestedBelowStepTimeout` and `unanalyzable`.

The check compares workflow values with the configured policy. It does not
fetch action metadata. For example, `aws-actions/configure-aws-credentials@v4`
ignores `action-timeout-s`, so a numeric value alone cannot enforce the deadline.

## Valid example

Every matching caller step has a literal `timeout-minutes`, and the direct
third-party action receives a bare numeric nested timeout strictly below the
120-second step cap.

```yaml
jobs:
  deploy:
    runs-on: ubuntu-slim
    steps:
      - uses: ./.github/actions/setup-aws
        timeout-minutes: 2
      - uses: aws-actions/configure-aws-credentials@v5
        timeout-minutes: 2
        with:
          aws-region: us-east-1
          action-timeout-s: 90
```

## Counterexample

A workflow step calls the local wrapper without `timeout-minutes`, or a
third-party call quotes the nested timeout number.

```yaml
jobs:
  deploy:
    runs-on: ubuntu-slim
    steps:
      - uses: ./.github/actions/setup-aws
      - uses: aws-actions/configure-aws-credentials@v5
        timeout-minutes: 2
        with:
          aws-region: us-east-1
          action-timeout-s: "90"
```

With `nestedBelowStepTimeout: true`, a 150-second deadline exceeds the
120-second step cap (and a 120-second deadline also fails because the deadlines
are equal).

```yaml
jobs:
  deploy:
    runs-on: ubuntu-slim
    steps:
      - uses: aws-actions/configure-aws-credentials@v5
        timeout-minutes: 2
        with:
          aws-region: us-east-1
          action-timeout-s: 150
```

## Related rules

[`github-actions-job-timeouts`](github-actions-job-timeouts.md) sets the job
ceiling. [`github-actions-composite-step-schema`](github-actions-composite-step-schema.md)
keeps workflow-only timeout keys out of composite steps.
[`github-actions-action-input-policy`](github-actions-action-input-policy.md)
requires or bans `with` inputs for configured action families.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/github-actions-action-timeout-pair.md).
