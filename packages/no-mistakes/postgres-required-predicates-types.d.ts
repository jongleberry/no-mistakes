import type { Unanalyzable } from "./traversal-types";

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
  executorOptionProperties?: string[];
  trustedSqlTags?: { module: string; name: string }[];
  sqlLiteralHelpers?: string[];
  unanalyzable?: Unanalyzable;
  unanalyzableSql?: PostgresRequiredPredicatesUnanalyzableSql;
}
