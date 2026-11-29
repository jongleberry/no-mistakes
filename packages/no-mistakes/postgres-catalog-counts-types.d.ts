/** Catalog selector for a numeric shape ratchet. */
export type PostgresCatalogCountSelector =
  | { kind: "tables" | "triggers" | "indexes" }
  | { kind: "table-columns"; columns: string[] }
  | { kind: "table-name" | "column-name"; pattern: string }
  | { kind: "table-index-count"; above: number };

/** A named selector and optional regex exclusions for its object keys. */
export interface PostgresCatalogCountShape {
  name: string;
  select: PostgresCatalogCountSelector;
  exclude?: string[];
}

/** Configuration options for the `postgres-catalog-counts` rule. */
export interface PostgresCatalogCountsOptions {
  schemaCatalogPath: string;
  baselineFile: string;
  shapes?: PostgresCatalogCountShape[];
}
