import type { Unanalyzable } from "./traversal-types";

/** An intentional exception to `postgres-json-relation-ids`. */
export interface PostgresJsonRelationIdsAllowEntry {
  /** `table:<name>` or `column:<table>.<column>`. */
  object: string;
  /** Why this stored identifier does not need a same-row foreign key. */
  reason: string;
}

/** Options for the advisory `postgres-json-relation-ids` check rule. */
export interface PostgresJsonRelationIdsOptions {
  /** Optional schema supplement for facts unavailable from migrations. */
  schemaCatalogPath?: string;
  /** Regex for top-level JSON object keys that look like row identifiers; unset disables this check. */
  idKeyPattern?: string;
  /** Maps matching JSON keys to candidate same-row foreign-key columns. */
  keyColumnMap?: Record<string, string>;
  /** Regex for unique `bytea` or `text` fingerprint column names; unset disables this check. */
  fingerprintNamePattern?: string;
  /** Explicit exceptions, each with a nonempty reason. Use the generated table name for positional writes resolved through runtimeTables. */
  allow?: PostgresJsonRelationIdsAllowEntry[];
  include?: string[];
  exclude?: string[];
  sqlInclude?: string[];
  importSpecifier?: string;
  /** Replaces default executor names; mutually exclusive with extraExecutorNames. */
  executorNames?: string[];
  /** Extends query/read/write; mutually exclusive with executorNames. */
  extraExecutorNames?: string[];
  /** Removes names after replacement/defaults and extras are selected. */
  excludeExecutorNames?: string[];
  executorFactoryNames?: string[];
  executorTypeNames?: string[];
  /** Each name selects an exact export or dotted member path such as sql.unsafe. */
  trustedSqlTags?: { module: string; name: string }[];
  /** Policy for executed queries that could not be read and may write a column. The rule is advisory, so "report" does not fail the check (default: "advise"). */
  unanalyzable?: Unanalyzable;
}
