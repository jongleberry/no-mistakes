# `dynamodb-access-budgets`

Opt-in cost, amplification, capacity, and contention-fault budget evaluation
over sanitized JSON or YAML DynamoDB metrics. Runs independently of AWS
credentials and static SDK AST analysis.

## Setup

Supply inline `metrics`, explicit `metricsPaths`, or discovery through
`include` or `exclude`. For `unmatched-metrics`, check the positive globs
against the project roots. For `missing-fault-scenario`, record the named
scenario with its required faults in at least one input.

```yaml
rules:
  - rule: dynamodb-access-budgets
    scope: repository
    options:
      metricsPaths:
        - metrics/history.json
      defaultBudget:
        maxEvaluatedItems: 500
        maxScanToVisibleRatio: 5.0
        requireCapacityKnown: true
```

## Options and defaults

| Option | Default | Meaning |
| --- | --- | --- |
| `metricsPaths` | `[]` | Paths to sanitized JSON/YAML metrics files. |
| `metrics` | unset | Inline `{ scenarios: [...] }` sanitized metrics payload. |
| `budgets` | `[]` | Per-scenario budget thresholds (`scenario` optional; omitted acts as fallback). |
| `defaultBudget` | unset | Default budget thresholds applied when no scenario-specific budget matches. |
| `include` | `[]` | Candidate globs when discovering metrics files without explicit `metricsPaths`. |
| `exclude` | `[]` | Excluded path globs. |

Each budget object accepts `maxRequests`, `maxPages`, `maxRetries`,
`maxEvaluatedItems`, `maxScanToVisibleRatio`, `maxReadCapacityUnits`,
`maxWriteCapacityUnits`, `requireCapacityKnown`, `requiredFaults`
(`transaction_conflict`, `throttling`, `partial_batch`, `stale_index_read`,
`duplicate_delivery`), `allowUnboundedFaultRetries`, `allowLostUpdates`, and
`allowDuplicateEffects`.

Inputs containing raw item payloads or raw tenant keys (`item`, `items`,
`attributes`, `tenantId`, `tenantKey`, `pkValue`, `skValue`) are rejected.
Missing capacity totals remain `unknown` rather than being coerced to `0`, and
`source` (`simulated` vs `measured`) is preserved in every summary.

Record `requests`, `pages`, `retries` and `scannedCount` on each event when their budgets apply. For amplification include both `scannedCount` and `visibleRows`. The input aliases `evaluatedItems` and `returnedItems` map to `scannedCount` and `count`. Use explicit zeroes for measured zeroes. Missing measurements make totals `null`. A supplied payload with no scenarios triggers `missing-cost-scenario` for cost or capacity limits.

Record `retryBounded`, `lostUpdates` and `duplicateEffects` on every fault event. Missing values trigger `unknown-retry-bound`, `unknown-lost-updates` and `unknown-duplicate-effects` respectively. The corresponding `allow*` options waive those invariants. A recorded unbounded retry still fails when another event omits its retry bound.

## Fix

- Narrow table/index reads using partition and sort-key ranges so `evaluatedItems` matches `visibleRows`.
- Replace post-read application filtering with indexed queries so `scannedCount` is not inflated by discarded rows.
- Record measured or simulated RCU/WCU telemetry rather than omitting capacity metrics when `requireCapacityKnown: true`.
- Ensure retries under fault injection are bounded with zero lost updates and idempotent side effects (`duplicateEffects == 0`).

## Effort

Evaluates configured sanitized metrics in a single pass with no network calls
or live AWS credentials.

## Valid example

```json
// metrics/history.json
{
  "scenarios": [
    {
      "scenario": "bounded-sort-key-range",
      "source": "measured",
      "cardinality": 10000,
      "events": [
        {
          "operation": "query",
          "requests": 1,
          "pages": 1,
          "scannedCount": 12,
          "count": 12,
          "visibleRows": 12,
          "readCapacityUnits": 3.0,
          "writeCapacityUnits": 0.0
        }
      ]
    }
  ]
}
```

## Counterexample

```json
// metrics/history.json
{
  "scenarios": [
    {
      "scenario": "full-history-scan",
      "source": "simulated",
      "cardinality": 10000,
      "events": [
        {
          "operation": "scan",
          "requests": 10,
          "pages": 10,
          "scannedCount": 10000,
          "count": 12,
          "visibleRows": 12,
          "readCapacityUnits": 1280.0
        }
      ]
    }
  ]
}
```

## Suppression

Suppress a finding via rule scoping or standard config suppression in
`.no-mistakes.yml`, or keep `metrics` files clean by adjusting query bounds or
scoped scenario budgets.

## Related

- [`dynamodb budgets`](../docs/cli/dynamodb-budgets.md) runs metrics and budget checks directly from the CLI.
- [`dynamodb-access-safety`](dynamodb-access-safety.md) checks static SDK AST usage across Rust and TypeScript.

Use each scenario name once in `budgets`. Combine its cost limits and
`requiredFaults` in the same entry. Repeated names are configuration errors.

## Missing evidence

Missing counts and fault-recovery evidence use `unanalyzable` (default `report`). Choose `advise` for a warning or `ignore` to suppress uncertainty. Confirmed overruns and explicit `requireCapacityKnown` failures still block.
