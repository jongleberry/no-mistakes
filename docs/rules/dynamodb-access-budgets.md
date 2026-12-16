# `dynamodb-access-budgets`

Evaluates sanitized DynamoDB runtime or synthetic metrics against cost,
amplification, capacity, and fault-resilience budgets without live AWS
credentials or static SDK AST coupling.

## Why and when

Bounded operations can still incur excessive read amplification, consume
unbounded capacity, or fail under contention (`transaction_conflict`,
`throttling`, `partial_batch`, `stale_index_read`, `duplicate_delivery`).
Enable this opt-in rule to enforce quantitative request, page, retry, scanned-item,
amplification-ratio, and capacity budgets alongside fault-recovery invariants.

## What it catches

A cost budget needs a metrics source. Missing sources and discovery globs
that match no files can otherwise make an unevaluated budget look successful.
Project exclusions still apply. A named budget requiring contention faults
also requires its scenario to appear, even when other scenarios are present.
For example, a successful read cannot establish that a throttled retry ran.
A named cost limit alone applies only when its scenario is recorded.
Each scenario name must have a single budget. Splitting its cost and fault
requirements across entries could hide one requirement when metrics arrive.

Missing measurements follow the analysis policy. Confirmed overruns remain violations.

- Evaluations exceeding `maxRequests`, `maxPages`, `maxRetries`, `maxEvaluatedItems`, `maxReadCapacityUnits`, or `maxWriteCapacityUnits`.
- Excessive scan amplification (`scannedCount / visibleRows > maxScanToVisibleRatio`), including application-level filters where `count == scannedCount` but `visibleRows` is small.
- Missing consumed capacity when `requireCapacityKnown: true` (keeping omitted capacity as `unknown` and distinguishing `simulated` from `measured` sources).
- Unbounded retries under fault injection, lost updates (`lostUpdates > 0`), duplicate side effects (`duplicateEffects > 0`), or missing `requiredFaults`.
- Raw metrics payloads containing DynamoDB `item` / `items` / `attributes` or tenant key values (`tenantId`, `tenantKey`, `pkValue`, `skValue`).

A query returning 12 visible rows could have evaluated thousands of items. Without a measured evaluated count, neither the item limit nor the amplification ratio can be verified. Missing request, page and retry measurements likewise leave their respective caps unverified. A partial total can still prove that a limit was exceeded.

A recorded fault establishes that a scenario ran. Recovery also needs evidence that retries were bounded and that no updates were lost or effects duplicated. Each missing measurement produces its own finding unless that invariant was explicitly waived. An empty metrics payload cannot establish compliance with a cost or capacity limit.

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

Configuration, options, fix steps, suppression syntax, and contention fault
settings live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/dynamodb-access-budgets.md).
