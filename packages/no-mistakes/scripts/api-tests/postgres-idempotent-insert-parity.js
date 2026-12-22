const assert = require("node:assert/strict");
const { readFileSync } = require("node:fs");
const { join } = require("node:path");
const { execFileSync } = require("node:child_process");
const test = globalThis.test || require("node:test").test;

const compiled = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH?.endsWith(".node");
const ruleRoot = join(__dirname, "../../../../test-cases/rules/postgres-idempotent-insert");
const configsRoot = join(ruleRoot, "configs");

function fixturePath(...parts) {
  return join(ruleRoot, "fixture", ...parts);
}

function normalizeFindings(findings) {
  return findings.map(({ rule, file, line, message, target }) => ({
    rule,
    file,
    line,
    message,
    target,
  }));
}

function runPsql(url, args) {
  execFileSync("psql", [url, "-X", "-q", "-v", "ON_ERROR_STOP=1", ...args]);
}

test(
  "4-way parity: repository rule with catalog, rule with inline DDL, rule with generated catalog, and postgresIdempotentInsert()",
  { skip: !compiled },
  async () => {
    const cjs = require("../../index.js");
    const esm = await import("../../index.mjs");

    for (const suite of ["parity-suite", "parity-suite-clean"]) {
      const root = fixturePath(suite);
      const catalogConfig = join(configsRoot, "catalog-parity.yml");
      const inlineConfig = join(configsRoot, "inline-parity.yml");

      const repoCatalogReport = await cjs.check({ root, config: catalogConfig });
      assert.deepEqual(await esm.check({ root, config: catalogConfig }), repoCatalogReport);
      const inlineDdlReport = await cjs.check({ root, config: inlineConfig });

      const committedCatalog = JSON.parse(readFileSync(join(root, "schema.json"), "utf8"));
      const inputs = ["sql/001_batch.sql", "sql/002_batch.sql"].map((fileName) => ({
        fileName,
        sql: readFileSync(join(root, fileName), "utf8"),
      }));
      const batchOptions = {
        inputs,
        catalog: committedCatalog,
        replaySafeTriggerFunctions: ["fn_stamp_updated_at", "TouchOrderItems"],
        triggerWrittenColumns: { fn_stamp_updated_at: ["updated_at"] },
      };
      const napiReport = await cjs.postgresIdempotentInsert(batchOptions);
      assert.deepEqual(await esm.postgresIdempotentInsert(batchOptions), napiReport);
      const withDiagnostics = await cjs.collectDiagnostics(
        "postgresIdempotentInsert",
        batchOptions,
      );
      assert.deepEqual(withDiagnostics.result, napiReport);

      const expectedFindings = normalizeFindings(repoCatalogReport.rules);
      assert.deepEqual(normalizeFindings(inlineDdlReport.rules), expectedFindings, suite);
      assert.deepEqual(normalizeFindings(napiReport.findings), expectedFindings, suite);
      assert.deepEqual(napiReport.diagnostics, [], suite);

      if (suite === "parity-suite") {
        assert.equal(expectedFindings.length, 8, JSON.stringify(expectedFindings, null, 2));
      } else {
        assert.deepEqual(expectedFindings, []);
      }

      const adminUrl = process.env.NO_MISTAKES_TEST_POSTGRES_URL;
      if (adminUrl) {
        const dbName = `nm_test_${process.pid}_${suite.replace(/[^a-z0-9]/g, "_")}`;
        runPsql(adminUrl, ["-c", `DROP DATABASE IF EXISTS ${dbName} WITH (FORCE)`]);
        runPsql(adminUrl, ["-c", `CREATE DATABASE ${dbName} TEMPLATE template0`]);
        try {
          const url = new URL(adminUrl);
          url.pathname = `/${dbName}`;
          runPsql(url.toString(), ["-f", join(root, "ddl/000_schema.sql")]);
          process.env.NM_PARITY_DB_URL = url.toString();
          const generatedCatalog = await cjs.generatePostgresCatalog({
            connectionEnv: "NM_PARITY_DB_URL",
            schema: "public",
            coverage: "complete",
          });
          const liveReport = await cjs.postgresIdempotentInsert({
            ...batchOptions,
            catalog: generatedCatalog,
          });
          assert.deepEqual(
            normalizeFindings(liveReport.findings),
            expectedFindings,
            `${suite}:live`,
          );
        } finally {
          delete process.env.NM_PARITY_DB_URL;
          runPsql(adminUrl, ["-c", `DROP DATABASE IF EXISTS ${dbName} WITH (FORCE)`]);
        }
      }
    }
  },
);

test(
  "malformed SQL parity and missing/invalid/ordering-only catalog rejections",
  { skip: !compiled },
  async () => {
    const cjs = require("../../index.js");
    const malformedRoot = fixturePath("catalog-malformed-sql");
    const repoMalformed = await cjs.check({
      root: malformedRoot,
      config: join(configsRoot, "catalog.yml"),
    });
    const malformedCatalog = JSON.parse(readFileSync(join(malformedRoot, "schema.json"), "utf8"));
    const malformedSql = readFileSync(join(malformedRoot, "sql/001_malformed.sql"), "utf8");
    const napiMalformed = await cjs.postgresIdempotentInsert({
      inputs: [{ fileName: "sql/001_malformed.sql", sql: malformedSql }],
      catalog: malformedCatalog,
    });
    assert.deepEqual(
      normalizeFindings(napiMalformed.findings),
      normalizeFindings(repoMalformed.rules),
    );
    assert.equal(napiMalformed.diagnostics.length, 1);
    assert.equal(napiMalformed.diagnostics[0].fileName, "sql/001_malformed.sql");
    assert.equal(napiMalformed.diagnostics[0].line, 1);

    const orderingCatalog = JSON.parse(
      readFileSync(fixturePath("catalog-ordering/schema.json"), "utf8"),
    );
    await assert.rejects(
      () =>
        cjs.postgresIdempotentInsert({
          inputs: [
            {
              fileName: "001.sql",
              sql: "INSERT INTO items (id) VALUES (1) ON CONFLICT (id) DO NOTHING;",
            },
          ],
          catalog: orderingCatalog,
        }),
      /ordering-only coverage/,
    );
    const orderingCheck = await cjs.check({
      root: fixturePath("catalog-ordering"),
      config: join(configsRoot, "catalog.yml"),
    });
    assert.ok(Array.isArray(orderingCheck.incomplete) && orderingCheck.incomplete.length > 0);
  },
);

test(
  "partitionOf parent/leaf trigger timeline parity across repository check and postgresIdempotentInsert()",
  { skip: !compiled },
  async () => {
    const cjs = require("../../index.js");
    const cases = [
      ["catalog-partition-parent-drop-before-pass", 0],
      ["catalog-partition-parent-drop-before-fail", 1],
      ["catalog-partition-parent-drop-after-fail", 1],
      ["catalog-partition-parent-drop-after-pass", 0],
      ["catalog-partition-parent-create-fail", 1],
      ["catalog-partition-parent-create-pass", 0],
      ["catalog-partition-two-level-fail", 2],
      ["catalog-partition-two-level-pass", 0],
      ["catalog-partition-leaf-own-fail", 1],
      ["catalog-partition-leaf-own-pass", 0],
    ];
    for (const [fixture, expectedCount] of cases) {
      const root = fixturePath(fixture);
      const repoReport = await cjs.check({ root, config: join(configsRoot, "catalog.yml") });
      const catalog = JSON.parse(readFileSync(join(root, "schema.json"), "utf8"));
      const sql = readFileSync(join(root, "sql/001.sql"), "utf8");
      const napiReport = await cjs.postgresIdempotentInsert({
        inputs: [{ fileName: "sql/001.sql", sql }],
        catalog,
      });
      const expected = normalizeFindings(repoReport.rules);
      assert.equal(expected.length, expectedCount, `${fixture}: ${JSON.stringify(expected)}`);
      assert.deepEqual(normalizeFindings(napiReport.findings), expected, fixture);
      assert.deepEqual(napiReport.diagnostics, [], fixture);
    }
  },
);
