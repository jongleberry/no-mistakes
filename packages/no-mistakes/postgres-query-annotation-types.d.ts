import type { PostgresExecutorSyntax } from "./executed-postgres-sql-types";
import type { Effort, Unanalyzable } from "./traversal-types";

/** Backward-compatible SQL-specific name for the shared unanalyzable policy. */
export type PostgresUnanalyzableSql = Exclude<Unanalyzable, "error">;

/** Configuration options for the `postgres-require-query-annotation` check rule. */
export interface PostgresRequireQueryAnnotationOptions {
  include?: string[];
  exclude?: string[];
  importSpecifier?: string;
  /** Replaces default executor names; mutually exclusive with extraExecutorNames. */
  executorNames?: string[];
  /** Extends query/read/write; mutually exclusive with executorNames. */
  extraExecutorNames?: string[];
  /** Removes names after replacement/defaults and extras are selected. */
  excludeExecutorNames?: string[];
  executorSyntax?: PostgresExecutorSyntax;
  executorFactoryNames?: string[];
  executorTypeNames?: string[];
  /** Exact module#export wrappers accepting one string or interpolation-free template literal. */
  sqlLiteralHelpers?: string[];
  /** @deprecated At effort "low" only; ignored there and warns when configured. Still used at effort "max". */
  /** Each name selects an exact export or dotted member path such as sql.unsafe. */
  trustedSqlTags?: { module: string; name: string }[];
  effort?: Effort;
  unanalyzable?: Unanalyzable;
  unanalyzableSql?: PostgresUnanalyzableSql;
}
