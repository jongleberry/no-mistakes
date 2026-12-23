import type { WithInvocationOptions, WithInvocationResult } from "./invocation-types";

export interface SqlRelationsTag {
  /** A module specifier. Its subpaths match too. */
  module: string;
  /** The exported name of the tag, or `default` for a default import. */
  name: string;
}

export interface SqlRelationsOptions {
  /** A nonempty list of TS/JS files, relative to `root` or absolute. */
  files: [string, ...string[]];
  /** The only tags trusted as SQL. A tag is matched by its import, not its spelling. */
  sqlTags: [SqlRelationsTag, ...SqlRelationsTag[]];
  /**
   * Keep only these relations, each `name` or `schema.name`, read as SQL reads
   * them. `items` matches `items` in any schema or none. `public.items` matches
   * `public.items` and an unqualified `items`. Qualifiers and unresolved rows
   * are never filtered.
   */
  relations?: string[];
  /** Project root. Defaults to the current working directory. */
  root?: string;
}

/** What the statement does to the relation. */
export type SqlRelationAccess = "read" | "write" | "unknown";

export interface SqlRelation {
  file: string;
  line: number;
  /** `name` or `schema.name`, folded as PostgreSQL folds it. */
  relation: string;
  access: SqlRelationAccess;
}

export interface SqlRelationQualifier {
  file: string;
  line: number;
  /** A column qualifier that no relation or alias in the same template binds. */
  qualifier: string;
}

export type SqlRelationsUnresolvedReason =
  | "unreadable-file"
  | "unsupported-file"
  | "parse-error"
  | "unknown-tag"
  | "unparsed-template"
  | "unread-statement"
  | "dynamic-relation"
  | "unread-interpolation"
  | "unread-append";

export interface SqlRelationsUnresolved {
  file: string;
  line: number;
  reason: SqlRelationsUnresolvedReason;
}

export interface SqlRelationsResult {
  relations: SqlRelation[];
  qualifiers: SqlRelationQualifier[];
  /** SQL that may name relations missing from `relations`. */
  unresolved: SqlRelationsUnresolved[];
}

/** Return the relations named by the SQL templates of the given files asynchronously. */
export function sqlRelations(
  options: WithInvocationOptions<SqlRelationsOptions>,
): Promise<WithInvocationResult<SqlRelationsResult>>;
