import type { DynamodbAnalyzeOptions, DynamodbAnalyzeReport } from "./dynamodb-types";
import type { WithInvocationOptions, WithInvocationResult } from "./invocation-types";

/** Extract static AWS SDK DynamoDB access facts for Rust and TypeScript sources asynchronously. */
export function analyzeDynamodb(
  options?: WithInvocationOptions<DynamodbAnalyzeOptions>,
): Promise<WithInvocationResult<DynamodbAnalyzeReport>>;
