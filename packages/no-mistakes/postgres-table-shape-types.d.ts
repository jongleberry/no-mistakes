/** Column requirement on a matching catalog table. */
export type PostgresTableShapeColumn = (
  | { name: string; namePattern?: never }
  | { name?: never; namePattern: string }
) & {
  type?: string;
  nullable?: boolean;
  foreignKey?: boolean;
  onDelete?: "cascade" | "restrict" | "set null" | "set default" | "no action";
  references?: string[];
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

/** Options for the `postgres-table-shape` catalog rule. */
export interface PostgresTableShapeOptions {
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
