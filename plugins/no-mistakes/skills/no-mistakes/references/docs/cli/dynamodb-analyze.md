# `dynamodb analyze`

Extract static DynamoDB operation facts (operations, tables, indexes,
key conditions, batch/transaction targets, pagination, and retries) from Rust
and TypeScript/JavaScript sources without live AWS credentials.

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

Repeated paths through one `finally` call contribute one fact per distinct operation and input. Separate calls on the same line each contribute a fact.
