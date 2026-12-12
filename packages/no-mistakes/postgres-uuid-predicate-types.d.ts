import type { Effort, Unanalyzable } from "./traversal-types";

/** Legacy SQL policy spelling; use Unanalyzable for the shared policy. */
export type PostgresUuidPredicateUnanalyzableSql = "fail" | "ignore" | "advise";

/** Configuration for `postgres-no-transformed-uuid-predicates`. */
export interface PostgresNoTransformedUuidPredicatesOptions {
  /** Optional schema supplement for facts unavailable from migrations. */
  schemaCatalogPath?: string;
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
  trustedSqlTags?: { module: string; name: string }[];
  /** Also report comparisons between wrapped columns on different relations. */
  checkTransformedJoins?: boolean;
  effort?: Effort;
  unanalyzable?: Unanalyzable;
  /** Covers unknown index state when a sibling equality binds a runtime join key. */
  unanalyzableSql?: PostgresUuidPredicateUnanalyzableSql;
}
