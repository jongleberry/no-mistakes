# `dynamodb budgets`

Evaluate sanitized runtime or synthetic DynamoDB metrics against cost,
amplification, capacity, and fault-resilience budgets without live AWS
credentials.

An empty report identifies the first supplied metrics file, or
`<inline-options>` for inline metrics alone. This makes the source of
missing observations visible even when no scenario was recorded.

Scenario totals distinguish an explicit zero from an incomplete measurement. The report groups counts by operation, table and index so a caller can identify which access patterns contributed to the cost. Limits still apply to the full scenario.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/dynamodb-budgets.md)
