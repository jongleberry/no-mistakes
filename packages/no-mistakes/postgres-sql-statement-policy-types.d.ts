import type { Effort, Unanalyzable } from "./traversal-types";

export type PostgresSqlStatementPolicyClause = "create-extension-version" | "drop-cascade";

/** Configuration for the `postgres-sql-statement-policy` rule. */
export interface PostgresSqlStatementPolicyOptions {
  include?: string[];
  exclude?: string[];
  sqlInclude?: string[];
  /** Omit for the default statement kinds, pass [] to disable, or list kinds / `ddl` / `transaction-control`. */
  bannedStatements?: string[];
  bannedSettings?: string[];
  /** Exact clause names to ban. Defaults to []. */
  planEvidence?: PostgresQueryPlanEvidence;
  bannedClauses?: PostgresSqlStatementPolicyClause[];
  singleStatementTransactions?: boolean;
  importSpecifier?: string;
  executorNames?: string[];
  extraExecutorNames?: string[];
  excludeExecutorNames?: string[];
  executorFactoryNames?: string[];
  executorTypeNames?: string[];
  trustedSqlTags?: { module: string; name: string }[];
  effort?: Effort;
  unanalyzable?: Unanalyzable;
  unanalyzableSql?: "fail" | "ignore" | "advise";
}

/** SQL query shapes that can require a checked-in plan scenario. */
export type PostgresQueryPlanShape =
  | "materialized"
  | "lateral"
  | "union"
  | "distinct"
  | "recursive-cte";

export interface PostgresQueryPlanEvidence {
  directory: string;
  shapes: PostgresQueryPlanShape[];
  /** Match parsed executor statements to checked-in JSON plans. */
  embeddedScenarios?: PostgresQueryPlanScenario[];
}

export interface PostgresQueryPlanScenario {
  id: string;
  /** One PostgreSQL statement. Copy this text into the JSON plan artifact. */
  sql: string;
}
