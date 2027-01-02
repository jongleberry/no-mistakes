/** Generated-column expression requirement on a matching table. */
export interface PostgresTableShapeGeneratedFrom {
  function: string;
  column: string;
}

/** Column requirement on a matching table. */
export type PostgresTableShapeColumn = (
  | { name: string; names?: never; namePattern?: never }
  | { name?: never; names: string[]; namePattern?: never }
  | { name?: never; names?: never; namePattern: string }
) & {
  type?: string;
  nullable?: boolean;
  foreignKey?: boolean;
  onDelete?: "cascade" | "restrict" | "set null" | "set default" | "no action";
  references?: string[];
  generatedFrom?: PostgresTableShapeGeneratedFrom;
};

/** Trigger requirement on a matching catalog table. */
export interface PostgresTableShapeTrigger {
  function: string;
  timing?: "before" | "after" | "instead-of";
  events?: ("insert" | "update" | "delete" | "truncate")[];
  forEachRow?: boolean;
}

/** Selection and requirements for one configured table shape. */
export interface PostgresTableShape {
  name: string;
  tablePattern: string;
  /** Exact column names the table must contain before this shape applies. */
  matchColumns?: string[];
  /** Regex pattern that at least one column name must match; captures expand in required column `name` and `names`. */
  matchColumnPattern?: string;
  /** Primary key column default function required before this shape applies. */
  matchPrimaryKeyDefaultFunction?: string;
  /** Source mode only. Allowed or forbidden types for each matchColumnPattern match. */
  allowedTypes?: string[];
  forbiddenTypes?: string[];
  /** Source mode only. Restrict the default function selector to this exact primary-key column. */
  matchPrimaryKeyColumn?: string;
  /** Ignore generated columns when evaluating `matchColumns`, `matchColumnPattern`, and `forbiddenColumns`. */
  storedColumnsOnly?: boolean;
  /** Require one exact, whitespace-delimited token in the table comment. */
  commentReasonTokens?: string[];
  /** Select RANGE parents with exactly one child and that child is the default. */
  matchDefaultOnlyRangePartition?: boolean;
  /** Report matching tables that share the same set of column names. */
  reportDuplicateColumnSets?: boolean;
  requiredColumns?: PostgresTableShapeColumn[];
  primaryKeyTypes?: string[];
  forbiddenColumns?: string[];
  requiredTriggers?: PostgresTableShapeTrigger[];
}

/** Options for the `postgres-table-shape` rule in catalog or source mode. */
export interface PostgresTableShapeOptions {
  mode?: "catalog" | "source";
  schemaCatalogPath?: string;
  sqlInclude?: string[];
  reportUnreferencedObjects?: boolean;
  /** Compare view filters against their creation-time column owners when checking writes. */
  reportWriteOnlyColumns?: boolean;
  reportDiscriminantTriggers?: boolean;
  reportDuplicateCountOwners?: boolean;
  shapes?: PostgresTableShape[];
  bannedTablePatterns?: { pattern: string; message: string }[];
  allow?: { object: string; reason: string }[];
}
