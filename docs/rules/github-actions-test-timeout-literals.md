# `github-actions-test-timeout-literals`

## Why and when

Use this rule when `github-actions-job-timeouts` owns timeout policy and tests
should verify relationships rather than duplicate policy literals.

## What it catches

It catches embedded timeout YAML literals and direct timeout equality assertions
in matching workflow tests.

## Valid example

A relational assertion compares values without restating the owned timeout
literal.

```ts
// .github/workflows/ci.test.mts
expect(step?.['timeout-minutes']).toBeLessThanOrEqual(job?.['timeout-minutes'])
```


## Related rules

[`github-actions-job-timeouts`](github-actions-job-timeouts.md) owns the
workflow timeout policy this rule protects from duplication.

## Counterexample

A workflow test embeds `timeout-minutes: 15` in a string, or asserts equality
against the owned literal.

```ts
// .github/workflows/ci.test.mts
expect(workflowSource).toContain('timeout-minutes: 15')
expect(step?.['timeout-minutes']).toBe(10)
```

Unused exception entries are not findings of this rule. They are reported as
`unused-allow-entry` under `reportUnusedAllowEntries` when complete evidence in
the checked scope proves that an entry suppressed no finding. Partial or
unanalyzable evidence defers that audit instead of guessing.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/github-actions-test-timeout-literals.md).
