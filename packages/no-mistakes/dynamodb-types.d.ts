import type { Unanalyzable } from "./traversal-types";

export type DynamoLanguage = "rust" | "typescript" | "go" | "python" | "csharp" | "swift";

export type DynamoOpKind =
  | "scan"
  | "query"
  | "getItem"
  | "putItem"
  | "updateItem"
  | "deleteItem"
  | "batchGetItem"
  | "batchWriteItem"
  | "transactWriteItems"
  | "transactGetItems"
  | "paginateQuery"
  | "paginateScan"
  | "unknown";

export type DynamoStaticValue<T> = { status: "known"; value: T } | { status: "unknown" };

export type DynamoPaginationState =
  | "notApplicable"
  | "boundedLoop"
  | "unboundedPaginator"
  | "singlePageExplicit"
  | "continuationTokenHandled"
  | "continuationTokenDropped"
  | "unknown";

export type DynamoRetryState =
  | "none"
  | "boundedWithBackoff"
  | "boundedImmediate"
  | "unboundedLoop"
  | "retryingFullBatch"
  | "unknown";

export type DynamoBatchUnprocessedState =
  | "notApplicable"
  | "handledOnlyUnprocessed"
  | "returnedToCaller"
  | "discarded"
  | "retriedFullBatch"
  | "unknown";

export interface DynamoTransactionTarget {
  table: DynamoStaticValue<string>;
  keyFingerprint: DynamoStaticValue<string>;
  line: number;
}

export interface DynamoOperationFact {
  language: DynamoLanguage;
  file: string;
  line: number;
  operation: DynamoOpKind;
  table: DynamoStaticValue<string>;
  indexName: DynamoStaticValue<string>;
  consistentRead: DynamoStaticValue<boolean>;
  keyConditionExpression: DynamoStaticValue<string>;
  filterExpression: DynamoStaticValue<string>;
  expressionAttributeNames: Record<string, string>;
  limit: DynamoStaticValue<number>;
  batchSize: DynamoStaticValue<number>;
  batchMinSize?: number;
  transactionTargets: DynamoTransactionTarget[];
  writtenAttributes: DynamoStaticValue<string[]>;
  writtenStringAttributes: Record<string, string>;
  partitionKeyLiteral?: string | null;
  inLoop: boolean;
  postReadFilter: boolean;
  pagination: DynamoPaginationState;
  unprocessed: DynamoBatchUnprocessedState;
  retry: DynamoRetryState;
  viaWrapper?: string | null;
  unresolvedBuilder: boolean;
}

export interface DynamoFileFacts {
  file: string;
  language: DynamoLanguage;
  operations: DynamoOperationFact[];
  unresolvedSendLines?: number[];
  parseError?: string;
}

export interface DynamodbAnalyzeOptions {
  /** Project root. Defaults to the current working directory. */
  root?: string;
  include?: string[];
  exclude?: string[];
  customWrappers?: string[];
}

export interface DynamodbAnalyzeReport {
  files: DynamoFileFacts[];
  operationsCount: number;
}

export interface DynamoIndexSchema {
  partitionKey: string;
  sortKey?: string;
}

export interface DynamoTableSchema {
  partitionKey: string;
  sortKey?: string;
  gsis?: Record<string, DynamoIndexSchema>;
  lsis?: Record<string, DynamoIndexSchema>;
  ttlAttribute?: string;
  tenantKeyAttribute?: string;
}

export interface DynamoSchema {
  tables: Record<string, DynamoTableSchema>;
}

export interface DynamoScanAllowEntry {
  file?: string;
  glob?: string;
  table?: string;
  reason: string;
}

export interface DynamoTenantKeyPolicy {
  attribute: string;
  requiredPrefix?: string;
  tables?: string[];
  excludeTables?: string[];
}

export interface DynamoTtlPolicy {
  attribute: string;
  tables?: string[];
  excludeTables?: string[];
}

export type DynamoWarningPolicy = "advise" | "report" | "ignore";

export interface DynamodbAccessSafetyOptions {
  schemaPath?: string;
  schema?: DynamoSchema;
  languages?: DynamoLanguage[];
  include?: string[];
  exclude?: string[];
  allowScans?: DynamoScanAllowEntry[];
  tenantKey?: DynamoTenantKeyPolicy;
  ttl?: DynamoTtlPolicy;
  warnings?: DynamoWarningPolicy;
  maxBatchGetItems?: number;
  maxBatchWriteItems?: number;
  maxTransactItems?: number;
  hotKeyLiterals?: string[];
  customWrappers?: string[];
  unanalyzable?: Unanalyzable;
}
