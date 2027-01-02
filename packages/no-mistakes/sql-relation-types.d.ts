import type { WithInvocationOptions, WithInvocationResult } from "./invocation-types";

export interface SqlRelationsTag {
  /** A module specifier. Its subpaths match too. */
  module: string;
  /** The exported name of the tag, or `default` for a default import. */
  name: string;
}

export interface SqlRelationsConstant {
  /** Exact TS/JS file in files, relative to root or absolute. */
  module: string;
  /** Named value export of a local const with a string or template initializer. */
  name: string;
}

/** Exact value import that returns its identifier argument unchanged. */
export interface SqlIdentifierHelper {
  module: string;
  name: string;
  /** Zero-based position of the preserved member path. */
  argumentIndex: number;
}

export interface SqlRelationsOptions {
  sqlIdentifierHelpers?: SqlIdentifierHelper[];
  /** A nonempty list of TS/JS files, relative to `root` or absolute. */
  files: [string, ...string[]];
  /**
   * The only tags trusted as SQL. A tag is matched by its import, not its spelling.
   * Supply at least one of sqlTags, sqlConstants or importSpecifier.
   */
  sqlTags?: [SqlRelationsTag, ...SqlRelationsTag[]];
  /** Inventory selected declarations independently of execution. */
  sqlConstants?: [SqlRelationsConstant, ...SqlRelationsConstant[]];
  /**
   * Module whose named imports provide configured SQL executors. Required when
   * any other executor option is set.
   */
  importSpecifier?: string;
  /** Replaces default executor names (`query`, `read`, `write`); mutually exclusive with `extraExecutorNames`. */
  executorNames?: string[];
  /** Extends `query`/`read`/`write`; mutually exclusive with `executorNames`. */
  extraExecutorNames?: string[];
  /** Removes names after replacement/defaults and extras are selected. */
  excludeExecutorNames?: string[];
  /** Named imports whose call result bound to a local is an executor. */
  executorFactoryNames?: string[];
  /** Imported type names whose annotated parameters are executors. */
  executorTypeNames?: string[];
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

/** A relation position whose runtime name remains unresolved. */
export interface SqlDynamicRelation {
  file: string;
  line: number;
  memberPath: string;
  access: "read" | "write";
}

export interface SqlRelationQualifier {
  file: string;
  line: number;
  /** A column qualifier that no relation or alias in the same template binds. */
  qualifier: string;
}

export type SqlRelationsUnresolvedReason =
  | "config-error"
  | "unreadable-file"
  | "unsupported-file"
  | "parse-error"
  | "unknown-tag"
  | "unparsed-template"
  | "unread-statement"
  | "dynamic-relation"
  | "unread-interpolation"
  | "unread-append"
  | "unread-argument";

export interface SqlRelationsUnresolved {
  file: string;
  line: number;
  reason: SqlRelationsUnresolvedReason;
  /** Configuration load failure or filesystem skip reason. */
  message?: string;
}

export interface SqlRelationsResult {
  relations: SqlRelation[];
  dynamicRelations?: SqlDynamicRelation[];
  qualifiers: SqlRelationQualifier[];
  /** SQL that may name relations missing from `relations`. */
  unresolved: SqlRelationsUnresolved[];
}

/** Return the relations named by the SQL templates of the given files asynchronously. */
export function sqlRelations(
  options: WithInvocationOptions<SqlRelationsOptions>,
): Promise<WithInvocationResult<SqlRelationsResult>>;
