# `github-actions-composite-step-schema`

## Why and when

Use this rule when composite actions are maintained locally. GitHub silently
ignores workflow-only keys in a composite step, so a syntactically valid action
can otherwise omit the intended runtime limit.

## What it catches

It rejects unsupported keys in `runs.steps` for `runs.using: composite`; Docker
and Node actions are outside the rule.

## Valid example

Each composite step uses only the documented step keys.

```yaml
# actions/clean/action.yml
name: Clean Action
runs:
  using: composite
  steps:
    - name: Setup
      uses: actions/checkout@main
    - name: Run script
      run: pnpm install
      shell: bash
```

## Counterexample

`timeout-minutes` is a workflow-only key. GitHub ignores it on a composite step.

```yaml
# actions/timeout/action.yml
name: Timeout Action
runs:
  using: composite
  steps:
    - name: Do something
      timeout-minutes: 5
      run: echo hello
      shell: bash
```

## Related rules

[`github-actions-action-timeout-pair`](github-actions-action-timeout-pair.md)
places timeouts on the caller step; [`github-actions-job-timeouts`](github-actions-job-timeouts.md)
sets the containing job limit.
[`github-actions-action-input-policy`](github-actions-action-input-policy.md)
judges `with:` inputs on composite `runs.steps` for each configured action family.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/github-actions-composite-step-schema.md).
