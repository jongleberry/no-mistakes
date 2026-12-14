# `dynamodb budgets`

Evaluate sanitized DynamoDB JSON or YAML metrics against cost, amplification,
capacity, and contention budgets without contacting AWS or loading credentials.

```sh
no-mistakes dynamodb budgets --root . --metrics metrics/cost.json --budget-config budgets.yml --format json
```

| Option | Meaning |
| --- | --- |
| `--root <PATH>` | Repository root directory (defaults to `.`). |
| `--metrics <PATH>` | Repeatable sanitized JSON/YAML metrics file path. |
| `--budget-config <PATH>` | Optional YAML/JSON configuration supplying `budgets` or `defaultBudget`. |
| `--format human\|json\|yml\|paths` | Output format (`human` default). Exits `1` when violations occur and `2` if raw items or tenant keys are present. |

The async Node equivalent is `dynamodbBudgets({ root, metricsPaths, metrics, budgetConfig, budgets, defaultBudget })` returning `DynamodbBudgetsReport`.
