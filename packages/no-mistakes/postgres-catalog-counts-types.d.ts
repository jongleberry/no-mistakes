import type { PostgresLegacyUnanalyzableSql } from "./postgres-bounded-statements-types";
import type { Unanalyzable } from "./traversal-types";

/** Catalog selector for a numeric shape ratchet. */
export type PostgresCatalogCountSqlShape =
  | "materialized"
  | "lateral"
  | "union"
  | "distinct"
  | "recursive-cte";

export type PostgresCatalogCountSelector =
  | { kind: "tables" | "triggers" | "indexes" }
  | { kind: "table-columns"; columns: string[] }
  | { kind: "table-name" | "column-name"; pattern: string }
  | { kind: "table-index-count"; above: number }
  | { kind: "trigger-cross-table-write" | "trigger-row-lock" | "sql-unanalyzable" }
  | { kind: "sql-shape"; shape: PostgresCatalogCountSqlShape };

/** A named selector and optional regex exclusions for its object keys. */
export interface PostgresCatalogCountShape {
  name: string;
  select: PostgresCatalogCountSelector;
  exclude?: string[];
}

/**
 * SQL statement key in a `postgres-catalog-counts` baseline or finding.
 * New findings append `@<short-hash>` (12 lowercase hex chars of the normalized
 * statement text) so moves within a file are matched by text while legacy
 * `path:line#ordinal` keys remain accepted.
 */
export type PostgresCatalogCountSqlKey =
  | `${string}:${number}#${number}`
  | `${string}:${number}#${number}@${string}`;

/** Committed JSON baseline mapping configured shape names to unique object keys. */
export type PostgresCatalogCountsBaseline = Record<string, string[]>;

/** Configuration options for the `postgres-catalog-counts` rule. */
export interface PostgresCatalogCountsOptions {
  include?: string[];
  exclude?: string[];
  importSpecifier?: string;
  executorNames?: string[];
  extraExecutorNames?: string[];
  excludeExecutorNames?: string[];
  executorFactoryNames?: string[];
  executorTypeNames?: string[];
  executorOptionProperties?: string[];
  executorOptions?: { name: string }[];
  trustedSqlTags?: { module: string; name: string }[];
  unanalyzable?: Unanalyzable;
  unanalyzableSql?: PostgresLegacyUnanalyzableSql;
  schemaCatalogPath?: string;
  /** Repository-relative baseline JSON (`PostgresCatalogCountsBaseline`). SQL keys accept an optional `@<short-hash>` suffix. */
  baselineFile: string;
  sqlInclude?: string[];
  shapes?: PostgresCatalogCountShape[];
}
