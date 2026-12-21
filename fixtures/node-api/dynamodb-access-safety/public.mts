import type {
  DynamoWarningPolicy,
  DynamodbAccessSafetyOptions,
  DynamodbAnalyzeOptions,
} from "no-mistakes";

export const warningsMode: DynamoWarningPolicy = "advise";

export const analyzeOpts: DynamodbAnalyzeOptions = {
  root: ".",
  include: ["src/**/*.ts", "src/**/*.rs"],
  customWrappers: ["execQuery"],
};

export const safetyOptions: DynamodbAccessSafetyOptions = {
  schemaPath: "dynamodb.schema.json",
  languages: ["rust", "typescript", "go", "python", "csharp", "swift"],
  allowScans: [{ table: "Backfill", reason: "Scheduled backfill" }],
  tenantKey: { attribute: "pk", requiredPrefix: "TENANT#" },
  ttl: { attribute: "expiresAt" },
  warnings: warningsMode,
  maxBatchGetItems: 100,
  maxBatchWriteItems: 25,
  maxTransactItems: 100,
};

// @ts-expect-error Only supported warning modes are public.
export const invalidWarnings: DynamoWarningPolicy = "warn";
