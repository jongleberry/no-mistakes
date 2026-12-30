import type { RuleFinding } from "./check-report-types";
import type { ExecutedPostgresTrustedSqlTag } from "./executed-postgres-sql-types";
import type { PostgresCompleteCatalogInput } from "./postgres-catalog-types";
import type { Unanalyzable } from "./traversal-types";

/** SQL unanalyzable policy accepted by `postgres-idempotent-insert`. */
export type PostgresIdempotentInsertUnanalyzableSql = "fail" | "ignore" | "advise" | "report";

/** YAML options for the `postgres-idempotent-insert` check rule. */
export interface PostgresIdempotentInsertOptions {
  /** Path to a complete `no-mistakes postgres catalog` snapshot (`coverage: "complete"`). */
  schemaCatalogPath?: string;
  include?: string[];
  exclude?: string[];
  sqlInclude?: string[];
  importSpecifier?: string;
  /** Replaces default executor names; mutually exclusive with `extraExecutorNames`. */
  executorNames?: string[];
  /** Extends default `query`/`read`/`write`; mutually exclusive with `executorNames`. */
  extraExecutorNames?: string[];
  /** Removes names after replacement/defaults and extras are selected. */
  excludeExecutorNames?: string[];
  executorFactoryNames?: string[];
  executorTypeNames?: string[];
  /** Each name selects an exact export or dotted member path such as sql.unsafe. */
  trustedSqlTags?: ExecutedPostgresTrustedSqlTag[];
  scanEmbedded?: boolean;
  checkConvergence?: boolean;
  checkVolatility?: boolean;
  checkArbiter?: boolean;
  checkTriggers?: boolean;
  checkGenerated?: boolean;
  replaySafeTriggerFunctions?: string[];
  triggerWrittenColumns?: Record<string, string[]>;
  unanalyzable?: Unanalyzable;
  unanalyzableSql?: PostgresIdempotentInsertUnanalyzableSql;
}

/** One ordered SQL source evaluated by `postgresIdempotentInsert()`. */
export interface PostgresIdempotentInsertSqlInput {
  fileName: string;
  sql: string;
}

/** Options for programmatic `postgresIdempotentInsert()` batch evaluation. */
export interface PostgresIdempotentInsertBatchOptions {
  /** Ordered SQL inputs evaluated in array order without executing SQL or caller code. */
  inputs: PostgresIdempotentInsertSqlInput[];
  /** Complete PostgreSQL schema catalog (`formatVersion: 2`, `coverage: "complete"`). */
  catalog: PostgresCompleteCatalogInput;
  replaySafeTriggerFunctions?: string[];
  triggerWrittenColumns?: Record<string, string[]>;
  checkConvergence?: boolean;
  checkVolatility?: boolean;
  checkArbiter?: boolean;
  checkTriggers?: boolean;
  checkGenerated?: boolean;
  unanalyzable?: Unanalyzable;
  unanalyzableSql?: PostgresIdempotentInsertUnanalyzableSql;
}

/** Explicit diagnostic for an SQL statement or chunk that could not be parsed. */
export interface PostgresIdempotentInsertDiagnostic {
  fileName: string;
  line: number;
  column: number;
  head: string;
  proceduralBody: boolean;
  message: string;
}

/** Replay-safety findings, advisories, and parse diagnostics from `postgresIdempotentInsert()`. */
export interface PostgresIdempotentInsertReport {
  findings: RuleFinding[];
  advisories: RuleFinding[];
  diagnostics: PostgresIdempotentInsertDiagnostic[];
}

/** Evaluate `postgres-idempotent-insert` on ordered SQL text and a complete catalog asynchronously. */
export function postgresIdempotentInsert(
  options: PostgresIdempotentInsertBatchOptions,
): Promise<PostgresIdempotentInsertReport>;
