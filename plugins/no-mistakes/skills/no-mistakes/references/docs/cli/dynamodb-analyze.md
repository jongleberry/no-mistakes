# `dynamodb analyze`

Extract static DynamoDB operation facts (operations, tables, indexes,
key conditions, batch/transaction targets, pagination, and retries) from Rust
and TypeScript/JavaScript sources without live AWS credentials.
For Go, include `**/*.go` to inspect AWS SDK v2 Query, Scan and GetItem calls
and simple paginator loops. Indirect clients yield unresolved lines.
For Python, include `**/*.py` to inspect `boto3` client, session, paginator,
and `Table` resource operations. Dynamic `**kwargs` and untraced receivers
yield unresolved lines.
Include `**/*.cs` or `**/*.swift` for local Amazon.DynamoDBv2 or AWSDynamoDB reads.

```sh
no-mistakes dynamodb analyze --root . --format json
```

| Option | Meaning |
| --- | --- |
| `--root <PATH>` | Repository root to inspect (defaults to `.`). |
| `--include <GLOB>` | Repeatable include glob narrowing selected files. |
| `--exclude <GLOB>` | Repeatable exclude glob skipping matching paths. |
| `--custom-wrapper <NAME>` | Repeatable wrapper callee forwarding DynamoDB commands. |
| `--format human\|json` | Output format (`human` default, `json` for structured facts). |

The async Node equivalent is `analyzeDynamodb({ root, include, exclude, customWrappers })` returning `DynamodbAnalyzeReport`.

Check each file’s optional `unresolvedSendLines` for sends with an unverified receiver or command. These lines are excluded from `operationsCount`.
