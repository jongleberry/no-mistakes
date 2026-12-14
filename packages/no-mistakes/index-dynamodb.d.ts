import type { DynamodbAnalyzeOptions, DynamodbAnalyzeReport } from "./dynamodb-types";
import type { DynamodbBudgetsOptions, DynamodbBudgetsReport } from "./dynamodb-budgets-types";
import type { WithInvocationOptions, WithInvocationResult } from "./invocation-types";

/** Extract static AWS SDK DynamoDB access facts for Rust and TypeScript sources asynchronously. */
export function analyzeDynamodb(
  options?: WithInvocationOptions<DynamodbAnalyzeOptions>,
): Promise<WithInvocationResult<DynamodbAnalyzeReport>>;

/** Evaluate sanitized DynamoDB runtime or synthetic metrics against configured cost and contention budgets. */
export function dynamodbBudgets(
  options: WithInvocationOptions<DynamodbBudgetsOptions>,
): Promise<WithInvocationResult<DynamodbBudgetsReport>>;
