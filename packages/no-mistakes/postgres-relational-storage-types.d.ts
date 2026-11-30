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

/** Options for the postgres-relational-storage rule. */
export interface PostgresRelationalStorageOptions {
  /** Repository-relative path to the complete PostgreSQL schema catalog (optional when inherited from projects.<name>.postgres). */
  schemaCatalogPath?: string;
  /** Extra scalar types treated as known, such as extension types and domains. */
  allowedTypes?: PostgresRelationalStorageTypeEntry[];
  /** Scalar types stored as encoded identifiers that need a foreign key. */
  encodedIdTypes?: PostgresRelationalStorageTypeEntry[];
  /** Generated foreign-key or self-root aliases, each with a reason. */
  aliases?: PostgresRelationalStorageColumnEntry[];
  /** Identifier columns that are opaque tokens rather than row references. */
  opaqueIds?: PostgresRelationalStorageColumnEntry[];
  /** JSON or JSONB columns that have been reviewed. */
  opaqueJson?: PostgresRelationalStorageColumnEntry[];
}
