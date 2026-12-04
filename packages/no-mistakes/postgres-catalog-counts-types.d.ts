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

/** Configuration options for the `postgres-catalog-counts` rule. */
export interface PostgresCatalogCountsOptions {
  schemaCatalogPath?: string;
  baselineFile: string;
  sqlInclude?: string[];
  shapes?: PostgresCatalogCountShape[];
}
