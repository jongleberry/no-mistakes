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
  /** Report JS/TS string literals, template literals, tagged templates, and `+` concatenations whose text parses as SQL statements. Defaults to false. */
  reportRawSqlLiterals?: boolean;
  /** Imported or global calls whose direct arguments are exempt from `reportRawSqlLiterals`. */
  rawSqlExemptCalls?: PostgresRawSqlExemptCall[];
  importSpecifier?: string;
  executorNames?: string[];
  extraExecutorNames?: string[];
  excludeExecutorNames?: string[];
  executorFactoryNames?: string[];
  executorTypeNames?: string[];
  /** Each name selects an exact export or dotted member path such as sql.unsafe. */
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
  /** Repository-relative `<id>.json` directory. Omit only when `scenarioManifests` is set and `embeddedScenarios` is not. */
  directory?: string;
  shapes: PostgresQueryPlanShape[];
  /** Match parsed executor statements to checked-in JSON plans. */
  embeddedScenarios?: PostgresQueryPlanScenario[];
  /** Union of static string-literal arrays exported by these modules. */
  scenarioManifests?: PostgresQueryPlanManifest[];
}

export interface PostgresQueryPlanManifest {
  /** Repository-relative module path. */
  file: string;
  /** Exported binding. Must be a static array of string literals (`as const` allowed). */
  binding: string;
}

export interface PostgresQueryPlanScenario {
  id: string;
  /** One PostgreSQL statement. Copy this text into the JSON plan artifact. */
  sql: string;
}

/** An imported or global call whose arguments are exempt from `reportRawSqlLiterals`. */
export interface PostgresRawSqlExemptCall {
  /** Module specifier (exact or subpath) for an imported call; omit for an unshadowed global call. */
  module?: string;
  /** Exported name (or dotted member path) when `module` is set, or global call path when omitted. */
  name: string;
}
