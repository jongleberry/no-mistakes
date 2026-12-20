# `github-actions-job-timeouts`

## Why and when

Use this rule to keep GitHub Actions jobs from running up to GitHub's default
six-hour limit and to ensure the job deadline leaves room for its steps.

## What it requires

Each executable job must set a supported literal `timeout-minutes`. Jobs that
call reusable workflows with `uses:` are skipped because GitHub rejects a
caller-side job timeout. Expressions such as `fromJSON(vars…)` do not satisfy
the literal requirement. An `allow` entry can raise a cap for a job with a
supported literal timeout, but cannot exempt a job from requiring one.
With `allowOnlyShrinks`, `check --base` reports an entry raised above its
merge-base cap and a new entry above `maxMinutes`. Lowering or removing an
entry passes. Applications match in document order, including one with no
scope or project target. YAML, JSON, and JSONC parse the same way as config
load. The option works in the root config and in auto-discovered config
fragments, so moving or splitting an application between files does not hide
a raise: a named application is compared with the application of that name at
the merge base wherever it was declared then. Names of these rows must be unique, so a
duplicate fails config load instead of matching the wrong application. A missing base or an unreadable
base config fails the run before findings. For an explicit config symlink,
Git follows the link as committed at the merge base, so changing its target
cannot hide a raised cap.

With `rejectStepExceedingJob`, the rule also reports a step whose literal
timeout exceeds its job timeout. With `rejectJobAtOrAboveStepSum`, it reports a
job timeout greater than or equal to the sum of step timeouts, when there are
at least two steps and every step has a supported literal upper bound accepted
by the rule's existing `timeout-minutes` parser. Missing, invalid, or malformed
step timeouts make the sum unprovable, so the sum check skips that job. It also
skips jobs with zero or one step and reusable-workflow calls. Conditional and
matrix steps count; composite action internals are not expanded, so only the
caller's timeout is considered.

This sum check keeps the job-level fail-fast deadline below the full
end-to-end budget implied by its top-level steps; it compares their literal
timeout bounds and does not estimate concurrent runtime budgets. A parallel
group whose outer step has no supported literal timeout makes the job's sum
unprovable, so the comparison skips that job. When both `rejectStepExceedingJob` and
`rejectJobAtOrAboveStepSum` are enabled, the job timeout must be at least the
longest step timeout and strictly less than the sum of all step timeouts.
Neither `maxMinutes` nor `allow` entries bypass the sum check.

## Valid example

With a cap of 10, these two step bounds sum to 13. The job timeout of 10 is at
least the longest step timeout (8) and below the sum, so it satisfies the
configured checks and cap.

```yaml
jobs:
  test:
    runs-on: ubuntu-slim
    timeout-minutes: 10
    steps:
      - run: echo again
        timeout-minutes: 5
      - run: echo last
        timeout-minutes: 8
```

## Counterexample

This job fails the sum check because its job timeout equals the two step bounds
combined (5 + 8 = 13).

```yaml
jobs:
  test:
    runs-on: ubuntu-slim
    timeout-minutes: 13
    steps:
      - run: echo again
        timeout-minutes: 5
      - run: echo last
        timeout-minutes: 8
```

## Related rules

[`github-actions-test-timeout-literals`](github-actions-test-timeout-literals.md)
keeps tests from duplicating this policy, while
[`github-actions-action-timeout-pair`](github-actions-action-timeout-pair.md)
covers nested action limits.
[`github-actions-action-input-policy`](github-actions-action-input-policy.md)
requires or bans `with:` inputs for each configured action family.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/github-actions-job-timeouts.md).
