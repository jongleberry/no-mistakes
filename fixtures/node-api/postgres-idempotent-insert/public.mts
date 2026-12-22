import {
  postgresIdempotentInsert,
  type PostgresCompleteCatalog,
  type PostgresIdempotentInsertBatchOptions,
  type PostgresIdempotentInsertDiagnostic,
  type PostgresIdempotentInsertOptions,
  type PostgresIdempotentInsertReport,
  type PostgresIdempotentInsertSqlInput,
  type PostgresIdempotentInsertUnanalyzableSql,
} from "no-mistakes";

const _policy: PostgresIdempotentInsertUnanalyzableSql = "report";

const _ruleOptions: PostgresIdempotentInsertOptions = {
  schemaCatalogPath: "db/schema.json",
  importSpecifier: "@example/db",
  extraExecutorNames: ["writePool"],
  excludeExecutorNames: ["read"],
  sqlInclude: ["migrations/**/*.sql"],
  replaySafeTriggerFunctions: ["touch_updated_at"],
  triggerWrittenColumns: { touch_updated_at: ["updated_at"] },
  checkConvergence: true,
  checkVolatility: true,
  checkArbiter: true,
  checkTriggers: true,
  checkGenerated: true,
  unanalyzable: "report",
  unanalyzableSql: _policy,
};

const _input: PostgresIdempotentInsertSqlInput = {
  fileName: "001_seed.sql",
  sql: "INSERT INTO items (id) VALUES (1) ON CONFLICT (id) DO NOTHING;",
};

const _batchOptions: PostgresIdempotentInsertBatchOptions = {
  inputs: [_input],
  catalog: {
    formatVersion: 2,
    coverage: "complete",
    schema: "public",
    tables: {},
    functions: {},
    enums: {},
    views: {},
    extensions: {},
  } satisfies PostgresCompleteCatalog,
  replaySafeTriggerFunctions: ["touch_updated_at"],
  triggerWrittenColumns: { touch_updated_at: ["updated_at"] },
  unanalyzable: "advise",
};

const _diagnostic: PostgresIdempotentInsertDiagnostic = {
  fileName: "002_bad.sql",
  line: 1,
  column: 1,
  head: "INSERT INTO",
  proceduralBody: false,
  message: "002_bad.sql:1: SQL statement `INSERT INTO` could not be parsed for postgres-idempotent-insert",
};

const _pending: Promise<PostgresIdempotentInsertReport> = postgresIdempotentInsert(_batchOptions);

export { _batchOptions, _diagnostic, _input, _pending, _policy, _ruleOptions };
