# `dynamodb analyze`

Extract static AWS SDK DynamoDB access facts for Rust (`aws-sdk-dynamodb`), Go SDK v2 reads, writes, batches and transactions, C# and Swift reads,
Python (`boto3`), and TypeScript/JavaScript (`@aws-sdk/client-dynamodb`, `@aws-sdk/lib-dynamodb`)
without contacting AWS or loading credentials.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/dynamodb-analyze.md)

The DynamoDB report from `analyzeDynamodb` (CLI `dynamodb analyze`) lists unverified sends in each file’s optional `unresolvedSendLines` array. These lines do not contribute to `operationsCount`.
