/** Which facts a generated catalog carries. It is stated in the catalog's `coverage` field. */
export type PostgresCatalogCoverage = "complete" | "ordering";
/** Explicit accessible relation names for requested schemas; an unrequested key is absent. */
export type PostgresSearchPathEvidence = Partial<Record<string, string[] | null>>;
export interface PostgresCatalogOptions {
  /** Environment variable containing a PostgreSQL connection URL; never pass secrets as options. */
  connectionEnv: string;
  /** Exact PostgreSQL schema name. */
  schema: string;
  /**
   * `complete` (the default) carries every schema fact, and every catalog rule accepts it.
   * `ordering` carries only what conflict and lock ordering need; other catalog rules reject it.
   */
  coverage?: PostgresCatalogCoverage;
  /** Opt in to evidence for these exact schemas; absent or inaccessible schemas become null. */
  searchPathSchemas?: string[];
  /**
   * Non-empty name to record as `currentDatabase` instead of the connected database's name.
   * Use the deployed database's name so regeneration does not depend on where it runs.
   */
  currentDatabase?: string;
  /** Default output representation. */
  format?: "json";
  /** Optional path to atomically replace with the generated catalog. Relative to the process cwd. */
  output?: string;
}
/** Request a Markdown schema reference as a string and optionally write it to `output`. */
export interface PostgresCatalogMarkdownOptions extends Omit<PostgresCatalogOptions, "format"> {
  format: "markdown";
}
export interface PostgresOrderingCatalog {
  formatVersion: 2;
  coverage: "ordering";
  schema: string;
  searchPathEvidence?: PostgresSearchPathEvidence;
  /** Exact database name that database-qualified SQL is matched against. Older catalogs may omit it. */
  currentDatabase?: string;
  tables: Record<string, PostgresCatalogTable>;
}
/** A catalog with every fact the catalog model holds. Every catalog rule accepts it. */
export interface PostgresCompleteCatalog {
  formatVersion: 2;
  coverage: "complete";
  schema: string;
  searchPathEvidence?: PostgresSearchPathEvidence;
  /** Exact database name that database-qualified SQL is matched against. Older catalogs may omit it. */
  currentDatabase?: string;
  tables: Record<string, PostgresCompleteCatalogTable>;
  functions: Record<string, PostgresCatalogFunction>;
  enums: Record<string, PostgresCatalogEnum>;
  /** Installed extensions in the whole database, keyed by name (quoted where required). Absent in older catalogs. */
  extensions?: Record<string, PostgresCatalogExtension>;
  views: Record<string, PostgresCatalogView>;
}
export type PostgresCatalog = PostgresOrderingCatalog | PostgresCompleteCatalog;
export interface PostgresCatalogColumn {
  dataType: string;
  nullable: boolean;
  ordinalPosition: number;
  defaultExpression: string | null;
  generated: "stored" | "virtual" | null;
  generatedExpression: string | null;
  /** Generated catalogs write `null` for a non-identity column. */
  identity: "a" | "d" | null;
  /** Schema-qualified collation such as `pg_catalog."C"`; `null` when it is the type's default. Absent in older catalogs. */
  collation?: string | null;
}
export interface PostgresCompleteCatalogColumn extends PostgresCatalogColumn {
  /** Generated catalogs write `null` without a column comment. */
  comment: string | null;
}
export interface PostgresCatalogIndexKey {
  column: string | null;
  opclass: string;
  collation: string | null;
  orderingSupported: boolean;
  expression: string;
  descending: boolean;
  nullsFirst: boolean;
}
export interface PostgresCatalogIndex {
  /** Whether an index on a partition is attached to a parent partitioned index. */
  attachedPartition?: boolean;
  accessMethod: string;
  unique: boolean;
  primary: boolean;
  constraintBacked: boolean;
  immediate: boolean;
  live: boolean;
  valid: boolean;
  ready: boolean;
  predicate: string | null;
  definition: string;
  keys: PostgresCatalogIndexKey[];
  /** Raw names of the `INCLUDE (...)` columns, never part of `keys`; empty when there are none. Absent in older catalogs. */
  includedColumns?: string[];
}
export interface PostgresCatalogComparisonOperand {
  schema: string;
  name: string;
}
export interface PostgresCatalogComparisonOverload {
  owner: string;
  symbol: string;
  left: PostgresCatalogComparisonOperand;
  right: PostgresCatalogComparisonOperand;
}
export interface PostgresCatalogUniqueConstraint {
  columns: string[];
}
export interface PostgresCompleteCatalogUniqueConstraint extends PostgresCatalogUniqueConstraint {
  /** `pg_get_constraintdef` text such as `UNIQUE (email) DEFERRABLE INITIALLY DEFERRED`; absent in older catalogs. */
  definition?: string;
}
export interface PostgresCatalogTable {
  /** Whether pg_cast permits implicit varchar to integer conversion. Absent means unknown. */
  implicitVarcharToIntegerCast?: boolean;
  /** Exact comparison symbols with other visible user-defined binary signatures. */
  varcharComparisonCompetitors?: string[];
  /** Visible competing binary signatures, including owning schemas and both operand types. */
  varcharComparisonOverloads?: PostgresCatalogComparisonOverload[];
  /** Visible exact varchar comparisons, keyed by operator symbol with the owning schema as value. */
  varcharOperators?: Record<string, string>;
  visibleVarcharComparison?: boolean;
  relationKind: "table" | "partitioned table";
  /** Optional parent table for hand-authored snapshots that include partition leaves. */
  partitionOf?: string;
  /** Ordinary inheritance parents; absent when none are recorded. */
  inheritedFrom?: string[];
  columns: Record<string, PostgresCatalogColumn>;
  /** `definition` is `pg_get_constraintdef` text such as `PRIMARY KEY (id)`; absent in older catalogs. */
  primaryKey: { columns: string[]; definition?: string } | null;
  uniqueConstraints: Record<string, PostgresCatalogUniqueConstraint>;
  indexes: Record<string, PostgresCatalogIndex>;
}
export interface PostgresCatalogForeignKey {
  columns: string[];
  referencedTable: string;
  referencedColumns: string[];
  onDelete: "NO ACTION" | "RESTRICT" | "CASCADE" | "SET NULL" | "SET DEFAULT";
  onUpdate: "NO ACTION" | "RESTRICT" | "CASCADE" | "SET NULL" | "SET DEFAULT";
  validated: boolean;
  /** True when PostgreSQL can postpone the constraint check. Hand-written or older catalogs may omit the field; omission is read as false. */
  deferrable?: boolean;
  /** `pg_get_constraintdef` text; it ends in `NOT VALID` when an enforced key is not validated (a PostgreSQL 18 `NOT ENFORCED` key ends in `NOT ENFORCED`). Absent in older catalogs. */
  definition?: string;
}
export type PostgresCatalogPolicyCommand = "all" | "select" | "insert" | "update" | "delete";
export interface PostgresCatalogPolicyDetails {
  /** Raw role names as in `pg_policies.roles`, including `"public"` for `PUBLIC`. */
  roles: string[];
  /** `pg_get_expr(polqual, polrelid)` `USING` predicate, or `null` when omitted. */
  using: string | null;
  /** `pg_get_expr(polwithcheck, polrelid)` `WITH CHECK` expression, or `null` when omitted. */
  withCheck: string | null;
}
export interface PostgresCatalogRowSecurity {
  enabled: boolean;
  forced: boolean;
  /** Policy commands keyed by name, quoted where required. */
  policies: Record<string, PostgresCatalogPolicyCommand>;
  /** Policy roles and predicates keyed by policy name, quoted where required. Absent in older catalogs. */
  policyDetails?: Record<string, PostgresCatalogPolicyDetails>;
}
export interface PostgresCatalogPhysicalPartition {
  key: string;
  /** Generated for every partitioned table. True for a sole DEFAULT child, even if partitioned.
   * False for all other shapes. */
  defaultOnly?: boolean;
  /** True for a sole DEFAULT leaf. False for other shapes, including a partitioned DEFAULT.
   * Retained children and omittedPartitionLeaves together cannot exceed one when true.
   * Older catalogs may omit this field. */
  defaultLeafOnly?: boolean;
}
export interface PostgresCompleteCatalogTable extends Omit<
  PostgresCatalogTable,
  "columns" | "uniqueConstraints"
> {
  columns: Record<string, PostgresCompleteCatalogColumn>;
  uniqueConstraints: Record<string, PostgresCompleteCatalogUniqueConstraint>;
  /** Generated catalogs write `null` without a table comment. */
  comment: string | null;
  /** Whether PostgreSQL records a direct inheritance child or partition in any schema. */
  hasDescendants?: boolean;
  /** Row-level security evidence. Absent in catalogs generated by older versions. */
  rowSecurity?: PostgresCatalogRowSecurity;
  /** Number of ordinary partition leaves omitted from this table’s catalog inventory. */
  omittedPartitionLeaves?: number;
  /** `pg_get_partkeydef` text such as `RANGE (created_at)`; `null` unless partitioned. */
  physicalPartition: PostgresCatalogPhysicalPartition | null;
  /** Excludes PostgreSQL bookkeeping rows for individual referenced partitions. */
  foreignKeys: Record<string, PostgresCatalogForeignKey>;
  /** `definition` is `pg_get_constraintdef` text; NOT NULL constraints are not checks. */
  checkConstraints: Record<string, { definition: string; validated: boolean }>;
  /** `definition` is `pg_get_triggerdef` text; internal triggers are omitted. */
  triggers: Record<string, { definition: string }>;
}
/** A complete-catalog column accepted as input. Generated catalogs satisfy it; hand-written or older catalogs may omit serde-defaulted facts. */
export type PostgresCompleteCatalogInputColumn = Omit<
  PostgresCompleteCatalogColumn,
  "comment" | "identity"
> & {
  /** Generated catalogs write `null` for a non-identity column. Input omission is read as null. */
  identity?: "a" | "d" | null;
  /** Generated catalogs write `null` without a column comment. Input omission is read as null. */
  comment?: string | null;
};
/** A complete-catalog table accepted as input. Generated catalogs satisfy it; hand-written or older catalogs may omit serde-defaulted facts. */
export type PostgresCompleteCatalogInputTable = Omit<
  PostgresCompleteCatalogTable,
  "columns" | "comment" | "physicalPartition"
> & {
  columns: Record<string, PostgresCompleteCatalogInputColumn>;
  /** Generated catalogs write `null` without a table comment. Input omission is read as null. */
  comment?: string | null;
  /** Generated catalogs write `null` unless partitioned. Input omission is read as null. */
  physicalPartition?: PostgresCatalogPhysicalPartition | null;
};
/** A saved or hand-written complete catalog accepted by programmatic catalog inputs. */
export type PostgresCompleteCatalogInput = Omit<PostgresCompleteCatalog, "tables"> & {
  tables: Record<string, PostgresCompleteCatalogInputTable>;
};
/** Keyed by name and identity arguments, such as `touch()` or `over(a integer)`. */
export interface PostgresCatalogFunction {
  /** Whether the function returns a set (`pg_proc.proretset`); older snapshots fall back to declared RETURNS types. */
  returnsSet?: boolean;
  /** `pg_get_functiondef` text. */
  definition: string;
}
export interface PostgresCatalogExtension {
  /** Raw name of the schema that holds the extension's objects. */
  schema: string;
  /** `pg_extension.extversion`. */
  version: string;
}
export interface PostgresCatalogEnum {
  /** Labels in `enumsortorder`. */
  values: string[];
}
export interface PostgresCatalogViewColumn {
  /** PostgreSQL type as rendered by `format_type`. */
  dataType: string;
  /** One-based output position. */
  ordinalPosition: number;
}
export interface PostgresCatalogView {
  /** Raw column names, present on catalog snapshots with view column metadata. */
  columns?: Record<string, PostgresCatalogViewColumn>;
  /** Absent in older snapshots; regenerate the catalog before checking view indexes. */
  indexes?: Record<string, PostgresCatalogIndex>;
  materialized: boolean;
  /** `pg_get_viewdef` text. */
  definition: string;
  comment: string | null;
}
