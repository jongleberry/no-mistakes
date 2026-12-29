import type { PostgresLegacyUnanalyzableSql } from "./postgres-bounded-statements-types";
import type { Unanalyzable } from "./traversal-types";

/** YAML options for the opt-in `postgres-lock-reason` check. */
export interface PostgresLockReasonOptions {
  /** Rule-local source file include globs. */
  include?: string[];
  /** Rule-local source file exclude globs (for example test files and test helpers). */
  exclude?: string[];
  /** Native SQL file include globs. */
  sqlInclude?: string[];
  /** Module specifier exporting configured PostgreSQL executors. */
  importSpecifier?: string;
  /** Explicit executor function or method names. Without `importSpecifier`, `[]` selects no executor calls. With `importSpecifier`, `[]` keeps the default `[query, read, write]`. Factory and type receivers select executors independently. */
  executorNames?: string[];
  /** Additional executor names appended to the defaults. */
  extraExecutorNames?: string[];
  /** Executor names excluded from scanning. */
  excludeExecutorNames?: string[];
  /** Factory function names whose returned or callback values act as executors. */
  executorFactoryNames?: string[];
  /** TypeScript type names whose values act as executors. */
  executorTypeNames?: string[];
  /** Option property names on executor calls whose values select an executor override, such as `query` for `{ query: tx }`. */
  executorOptionProperties?: string[];
  /** Structured executor option properties whose values select an executor override, such as `{ name: "query" }` for `{ query: tx }`. */
  executorOptions?: { name: string }[];
  /** Trusted tagged template helpers whose interpolated SQL is scanned. */
  /** Each name selects an exact export or dotted member path such as sql.unsafe. */
  trustedSqlTags?: { module: string; name: string }[];
  /** Which argument of a function from `importSpecifier` is SQL, counted from zero; without `statementArgument`, none is. */
  libraryFunctions?: { name: string; statementArgument?: number }[];
  /**
   * Configured TypeScript or SQL helper function names that acquire locks.
   * A TypeScript helper's reason comment can follow a callback body within the call's arguments.
   * A callback's scope includes a same-line reason immediately after a concise arrow's expression.
   */
  helpers?: string[];
  /** Reason comment marker before the colon (default: "lock-reason"). */
  marker?: string;
  /** Maximum number of lock sites without a reason marker in this rule application. */
  maxUnmarked?: number;
  /** Policy for unresolved SQL, parse failures, stored routine bodies, or unresolved executors (default: "advise"). */
  unanalyzable?: Unanalyzable;
  /** Legacy SQL policy. Use unanalyzable for new applications. */
  unanalyzableSql?: PostgresLegacyUnanalyzableSql | "report";
  /** Report configured executorFactoryNames / executorTypeNames absent from scanned imports. */
  reportUnmatchedExecutorNames?: boolean;
}
