import type {
  PostgresCatalogCountsOptions,
  PostgresLockReasonOptions,
} from "../../../packages/no-mistakes/index.js";

const counts = {
  baselineFile: "counts.json",
  include: ["src/**/*.ts"],
  importSpecifier: "@example/db",
  executorFactoryNames: ["transaction"],
  executorTypeNames: ["TransactionQuery"],
  unanalyzableSql: "advise",
  shapes: [{ name: "unions", select: { kind: "sql-shape", shape: "union" } }],
} satisfies PostgresCatalogCountsOptions;

const locks = {
  importSpecifier: "@example/db",
  executorNames: ["query"],
  unanalyzableSql: "fail",
} satisfies PostgresLockReasonOptions;

void counts;
void locks;

export const strictLocks = {
  ...locks,
  unanalyzableSql: "report",
} satisfies PostgresLockReasonOptions;
export const strictCounts = {
  baselineFile: "counts.json",
  unanalyzable: "report",
} satisfies PostgresCatalogCountsOptions;
