import type { PostgresHeldClientImportedCallsTransactionFactory } from "./postgres-held-client-imported-calls-types";
import type { Unanalyzable } from "./traversal-types";

/** Helper whose inline callback runs inside a transaction that always rolls back. */
export interface PostgresExplainWriteRollbackHelper {
  /** Module specifier or repository-relative path that exports the helper. */
  module: string;
  /** Exported function name (or `"default"` for default exports); matches named, default, and namespace imports. */
  export: string;
  /** Zero-based argument index of the inline callback (default: 0). */
  callbackArgument?: number;
}

/** YAML options for the opt-in `postgres-explain-write-rollback` check. */
export interface PostgresExplainWriteRollbackOptions {
  /** Globs for standalone SQL scripts run with autocommit enabled. */
  sqlInclude?: string[];
  /** Globs narrowing JS/TS files scanned for embedded SQL executors. */
  include?: string[];
  /** Globs excluded from JS/TS embedded SQL scanning. */
  exclude?: string[];
  /** Module specifier whose executor imports are scanned in JS/TS files. */
  importSpecifier?: string;
  /** Explicit executor import names (or `"query"` for member `.query()` calls when `importSpecifier` is empty). */
  executorNames?: string[];
  /** Extra executor names appended to the default `query`/`read`/`write` imports. */
  extraExecutorNames?: string[];
  /** Executor names excluded from scanning. */
  excludeExecutorNames?: string[];
  /** Named imports whose call result bound to a local is an executor. */
  executorFactoryNames?: string[];
  /** Imported type names whose annotated parameters are executors. */
  executorTypeNames?: string[];
  /** Option property names carrying an override executor. */
  executorOptionProperties?: string[];
  /** Option objects `{ name }` carrying an override executor. */
  executorOptions?: { name: string }[];
  /** Named imports trusted as parameterized SQL template tags. */
  /** Each name selects an exact export or dotted member path such as sql.unsafe. */
  trustedSqlTags?: { module: string; name: string }[];
  /** Imported helpers whose inline callback always rolls back its transaction. */
  rollbackHelpers?: PostgresExplainWriteRollbackHelper[];
  /** Factories returning a transaction handle that can prove a rollback. */
  transactionFactories?: PostgresHeldClientImportedCallsTransactionFactory[];
  /** Policy for unparseable scripts, unknown savepoints, dynamic read-only settings, `DO` blocks that may run an `EXPLAIN`, or executed queries that could not be read and may be one (default: "advise"). */
  unanalyzable?: Unanalyzable;
}
