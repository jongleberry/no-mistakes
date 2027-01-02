import type { Effort, Unanalyzable } from "./traversal-types";

/** Each read of sourceTable must match a distinct instance of table by these columns. */
export interface PostgresRequiredMatch {
  sourceTable: string;
  sourceColumn: string;
  table: string;
  column: string;
}

export interface PostgresPredicateRelation {
  table: string;
  require?: string[];
  requireColumns?: string[];
}

export type PostgresRequiredPredicatesUnanalyzableSql = "fail" | "ignore" | "advise";
export type PostgresPartitionKeys = "off" | "require";

/** Rule configuration shared by check() and the check report in analyzeProject(). */
export interface PostgresRequiredPredicatesOptions {
  requireMatches?: PostgresRequiredMatch[];
  relations?: PostgresPredicateRelation[];
  partitionKeys?: PostgresPartitionKeys;
  partitionKeyExemptions?: { table: string; reason: string }[];
  allow?: { object: string; reason: string }[];
  schemaCatalogPath?: string;
  include?: string[];
  exclude?: string[];
  sqlInclude?: string[];
  importSpecifier?: string;
  executorNames?: string[];
  extraExecutorNames?: string[];
  excludeExecutorNames?: string[];
  executorFactoryNames?: string[];
  executorTypeNames?: string[];
  trustedSqlTags?: { module: string; name: string }[];
  effort?: Effort;
  unanalyzable?: Unanalyzable;
  unanalyzableSql?: PostgresRequiredPredicatesUnanalyzableSql;
}

/** An opaque source identity, such as a file name plus a variant suffix. */
export interface PostgresMatchInput {
  fileName: string;
  sql: string;
}

export interface PostgresRequireMatchesOptions {
  inputs: PostgresMatchInput[];
  requireMatches: PostgresRequiredMatch[];
}

export type PostgresMatchStatus = "valid" | "noProtectedReads" | "violation" | "incomplete";
export type PostgresMatchReason =
  | "parse-error"
  | "incomplete-query"
  | "unproven-match"
  | "no-statement";

export interface PostgresMatchViolation {
  line: number;
  check: string;
}

export interface PostgresMatchReport {
  fileName: string;
  status: PostgresMatchStatus;
  /** Distinct protected reads proven to exist. Counts can be partial when incomplete. */
  protectedReads: number;
  /** Reads satisfying all applicable pairs. */
  matchedReads: number;
  violations: PostgresMatchViolation[];
  /** Remain visible even alongside a definite violation. */
  incompleteReasons: PostgresMatchReason[];
}

/** Judge supplied SQL in input order without opening files or executing SQL. */
export function postgresRequireMatches(
  options: PostgresRequireMatchesOptions,
): Promise<PostgresMatchReport[]>;
