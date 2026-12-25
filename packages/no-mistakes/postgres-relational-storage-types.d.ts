export interface PostgresRelationalStorageTypeEntry {
  /** Scalar PostgreSQL type name, without an array suffix. */
  type: string;
  /** Nonempty explanation for allowing or classifying the type. */
  reason: string;
}

export interface PostgresRelationalStorageColumnEntry {
  /** Exact column:<table>.<column> catalog identity. */
  object: string;
  /** Nonempty explanation for the intentional exception. */
  reason: string;
}

export interface PostgresRelationalStoragePatternEntry {
  /** Regular expression matched against a column name or <table>.<column>. */
  pattern: string;
  /** Nonempty explanation for the pattern entry. */
  reason: string;
}

export type PostgresRelationalStorageExceptionEntry =
  | (PostgresRelationalStorageColumnEntry & { pattern?: never })
  | (PostgresRelationalStoragePatternEntry & { object?: never });

/** Options for the postgres-relational-storage rule. */
export interface PostgresRelationalStorageOptions {
  /** Repository-relative path to the complete PostgreSQL schema catalog (optional when inherited from projects.<name>.postgres). */
  schemaCatalogPath?: string;
  /** Extra scalar types treated as known, such as extension types and domains. */
  allowedTypes?: PostgresRelationalStorageTypeEntry[];
  /** Scalar types stored as encoded identifiers that need a foreign key. */
  encodedIdTypes?: PostgresRelationalStorageTypeEntry[];
  /** Regular expressions selecting scalar text columns as encoded identifiers by column name. */
  encodedIdNamePatterns?: PostgresRelationalStoragePatternEntry[];
  /** Generated foreign-key, multi-column COALESCE, or self-root aliases, each with a reason. */
  aliases?: PostgresRelationalStorageExceptionEntry[];
  /** Identifier columns that are opaque tokens rather than row references. */
  opaqueIds?: PostgresRelationalStorageExceptionEntry[];
  /** JSON or JSONB columns that have been reviewed. */
  opaqueJson?: PostgresRelationalStorageExceptionEntry[];
  /** Report unreviewed scalar json and jsonb columns (default true). Set false to turn off JSON review alone. */
  checkJson?: boolean;
  /** Report sole UUID primary keys with no foreign key and no generator (default false). */
  checkSharedPrimaryKeys?: boolean;
  /** Sole UUID primary keys intentionally shared without a foreign key or generator. */
  sharedPrimaryKeys?: PostgresRelationalStorageExceptionEntry[];
  /** Report identifier members of composite primary keys with no foreign key and no generator (default false). */
  checkCompositePrimaryKeys?: boolean;
  /** Also report composite primary key members with a uuidv7() or gen_random_uuid() default and no foreign key (default false). This includes a row's own id: list it in compositePrimaryKeys. Requires checkCompositePrimaryKeys. */
  checkGeneratedCompositePrimaryKeys?: boolean;
  /** Reviewed composite primary key members that have no foreign key, such as a row's own id. */
  compositePrimaryKeys?: PostgresRelationalStorageExceptionEntry[];
}
