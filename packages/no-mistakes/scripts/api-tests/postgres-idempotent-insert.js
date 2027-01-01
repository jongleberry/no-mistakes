const { assert, test, readFileSync, join, packageRoot } = require("./context");
const { withApi, envelope, fixtures } = require("./diagnostics-context");

test("postgres-idempotent-insert rule options, batch DTOs, and async facade are public", () => {
  const declarations = readFileSync(
    join(packageRoot, "postgres-idempotent-insert-types.d.ts"),
    "utf8",
  );
  const typeExports = readFileSync(join(packageRoot, "types.d.ts"), "utf8");
  const sourceTypes = readFileSync(join(packageRoot, "postgres-source-types.d.ts"), "utf8");
  const diagnostics = readFileSync(join(packageRoot, "diagnostics-types.d.ts"), "utf8");
  const collector = readFileSync(join(packageRoot, "diagnostics-collector.d.ts"), "utf8");

  assert.match(
    declarations,
    /export type PostgresIdempotentInsertUnanalyzableSql = "fail" \| "ignore" \| "advise" \| "report";/,
  );
  for (const name of [
    "PostgresIdempotentInsertOptions",
    "PostgresIdempotentInsertSqlInput",
    "PostgresIdempotentInsertBatchOptions",
    "PostgresIdempotentInsertDiagnostic",
    "PostgresIdempotentInsertReport",
  ]) {
    assert.match(declarations, new RegExp(`export interface ${name} \\{`));
  }
  for (const field of [
    "schemaCatalogPath?: string;",
    "replaySafeTriggerFunctions?: string[];",
    "triggerWrittenColumns?: Record<string, string[]>;",
    "checkConvergence?: boolean;",
    "checkVolatility?: boolean;",
    "checkArbiter?: boolean;",
    "checkTriggers?: boolean;",
    "checkGenerated?: boolean;",
    "unanalyzable?: Unanalyzable;",
    "unanalyzableSql?: PostgresIdempotentInsertUnanalyzableSql;",
    "fileName: string;",
    "sql: string;",
    "inputs: PostgresIdempotentInsertSqlInput[];",
    "catalog: PostgresCompleteCatalogInput;",
    "line: number;",
    "column: number;",
    "head: string;",
    "proceduralBody: boolean;",
    "message: string;",
    "findings: RuleFinding[];",
    "advisories: RuleFinding[];",
    "diagnostics: PostgresIdempotentInsertDiagnostic[];",
  ]) {
    assert.ok(declarations.includes(field), `missing public field ${field}`);
  }
  assert.match(typeExports, /export type \* from "\.\/postgres-idempotent-insert-types";/);
  assert.match(
    declarations,
    /export function postgresIdempotentInsert\(\s*options: PostgresIdempotentInsertBatchOptions,\s*\): Promise<PostgresIdempotentInsertReport>;/,
  );
  assert.match(
    sourceTypes,
    /export \{ postgresIdempotentInsert \} from "\.\/postgres-idempotent-insert-types";/,
  );
  assert.match(diagnostics, /postgresIdempotentInsert: typeof Api\.postgresIdempotentInsert;/);
  assert.match(
    collector,
    /operation: "postgresIdempotentInsert"[\s\S]*?Promise<DiagnosticsResult<Api\.PostgresIdempotentInsertReport>>;/,
  );
});

test("postgresIdempotentInsert forwards batch options asynchronously and supports diagnostics", async () => {
  const report = {
    findings: [
      {
        rule: "postgres-idempotent-insert",
        file: "001.sql",
        line: 1,
        message: "001.sql:1: INSERT must include ON CONFLICT or a conjunctive WHERE NOT EXISTS",
        target: "insert",
      },
    ],
    advisories: [],
    diagnostics: [],
  };
  const requests = [];

  await withApi(
    {
      postgresIdempotentInsertJson: async (json) => {
        const options = JSON.parse(json);
        requests.push(options);
        return options.__collectDiagnostics
          ? envelope(report, fixtures.diagnostics)
          : JSON.stringify(report);
      },
    },
    async (api) => {
      const options = {
        inputs: [{ fileName: "001.sql", sql: "INSERT INTO items (id) VALUES (1);" }],
        catalog: { formatVersion: 2, coverage: "complete", schema: "public", tables: {} },
        replaySafeTriggerFunctions: ["touch_updated_at"],
        triggerWrittenColumns: { touch_updated_at: ["updated_at"] },
      };
      const pending = api.postgresIdempotentInsert(options);
      assert.equal(typeof pending.then, "function");
      assert.deepEqual(await pending, report);

      const collected = await api.collectDiagnostics("postgresIdempotentInsert", options);
      assert.deepEqual(collected, { result: report, diagnostics: fixtures.diagnostics });
    },
  );

  assert.deepEqual(requests, [
    {
      inputs: [{ fileName: "001.sql", sql: "INSERT INTO items (id) VALUES (1);" }],
      catalog: { formatVersion: 2, coverage: "complete", schema: "public", tables: {} },
      replaySafeTriggerFunctions: ["touch_updated_at"],
      triggerWrittenColumns: { touch_updated_at: ["updated_at"] },
    },
    {
      inputs: [{ fileName: "001.sql", sql: "INSERT INTO items (id) VALUES (1);" }],
      catalog: { formatVersion: 2, coverage: "complete", schema: "public", tables: {} },
      replaySafeTriggerFunctions: ["touch_updated_at"],
      triggerWrittenColumns: { touch_updated_at: ["updated_at"] },
      __collectDiagnostics: true,
    },
  ]);
});
