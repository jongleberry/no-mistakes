export type DynamoMetricSource = "simulated" | "measured";

export type DynamoCapacityTotal = { status: "known"; value: number } | { status: "unknown" };

export type DynamoFaultKind =
  | "transaction_conflict"
  | "throttling"
  | "partial_batch"
  | "stale_index_read"
  | "duplicate_delivery";

export interface DynamoMetricEvent {
  operation?: string;
  table?: string;
  index?: string;
  tableName?: string;
  indexName?: string;
  evaluatedItems?: number;
  returnedItems?: number;
  requests?: number;
  pages?: number;
  retries?: number;
  scannedCount?: number;
  count?: number;
  visibleRows?: number;
  readCapacityUnits?: number;
  writeCapacityUnits?: number;
  fault?: DynamoFaultKind;
  retryBounded?: boolean;
  lostUpdates?: number;
  duplicateEffects?: number;
}

export interface DynamoMetricsScenarioInput {
  scenario: string;
  source: DynamoMetricSource;
  cardinality?: number;
  events?: DynamoMetricEvent[];
}

export interface DynamoMetricsInput {
  scenarios?: DynamoMetricsScenarioInput[];
}

export interface DynamoScenarioBudget {
  scenario?: string;
  maxRequests?: number;
  maxPages?: number;
  maxRetries?: number;
  maxEvaluatedItems?: number;
  maxScanToVisibleRatio?: number;
  maxReadCapacityUnits?: number;
  maxWriteCapacityUnits?: number;
  requireCapacityKnown?: boolean;
  requiredFaults?: DynamoFaultKind[];
  allowUnboundedFaultRetries?: boolean;
  allowLostUpdates?: boolean;
  allowDuplicateEffects?: boolean;
}

export interface DynamodbAccessBudgetsOptions {
  metricsPaths?: string[];
  metrics?: DynamoMetricsInput;
  budgets?: DynamoScenarioBudget[];
  defaultBudget?: DynamoScenarioBudget;
  include?: string[];
  exclude?: string[];
}

/** Incomplete measurements serialize as null, including partial totals. */
export interface DynamoUsageTotals {
  requests: number | null;
  pages: number | null;
  retries: number | null;
  evaluatedItems: number | null;
  returnedItems: number | null;
  visibleRows: number | null;
}

export interface DynamoAccessPattern extends DynamoUsageTotals {
  operation: string;
  table: string | null;
  index: string | null;
}

export interface DynamoScenarioSummary extends DynamoUsageTotals {
  file: string;
  scenario: string;
  source: DynamoMetricSource;
  cardinality: number | null;
  accessPatterns: DynamoAccessPattern[];
  scanToVisibleRatio: number | null;
  readCapacityUnits: DynamoCapacityTotal;
  writeCapacityUnits: DynamoCapacityTotal;
  observedFaults: DynamoFaultKind[];
  unboundedRetryFaults: number | null;
  lostUpdates: number | null;
  duplicateEffects: number | null;
}

export interface DynamoBudgetViolation {
  file: string;
  scenario: string;
  target: string;
  message: string;
}

export interface DynamodbBudgetsOptions {
  /** Project root. Defaults to the current working directory. */
  root?: string;
  metricsPaths?: string[];
  metrics?: DynamoMetricsInput;
  budgetConfig?: string;
  budgets?: DynamoScenarioBudget[];
  defaultBudget?: DynamoScenarioBudget;
}

export interface DynamodbBudgetsReport {
  scenarios: DynamoScenarioSummary[];
  violations: DynamoBudgetViolation[];
}
