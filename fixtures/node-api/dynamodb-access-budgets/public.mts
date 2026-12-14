import {
  dynamodbBudgets,
  type DynamoBudgetViolation,
  type DynamoCapacityTotal,
  type DynamoFaultKind,
  type DynamoMetricsInput,
  type DynamodbAccessBudgetsOptions,
  type DynamodbBudgetsOptions,
  type DynamodbBudgetsReport,
} from "../../../packages/no-mistakes/index.mjs";

export const budgetExampleOptions: DynamodbAccessBudgetsOptions = {
  metricsPaths: ["fixtures/dynamodb/budgets/cost-amplification.json"],
  defaultBudget: {
    maxRequests: 10,
    maxEvaluatedItems: 500,
    maxScanToVisibleRatio: 5,
    requireCapacityKnown: true,
    requiredFaults: ["transaction_conflict", "throttling"],
  },
};

export async function runBudgetCheck(opts: DynamodbBudgetsOptions): Promise<DynamodbBudgetsReport> {
  return dynamodbBudgets(opts);
}

export type {
  DynamoBudgetViolation,
  DynamoCapacityTotal,
  DynamoFaultKind,
  DynamoMetricsInput,
};
