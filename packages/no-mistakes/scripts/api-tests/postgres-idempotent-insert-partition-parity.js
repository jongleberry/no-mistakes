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
  return execFileSync("psql", [url, "-X", "-q", "-t", "-A", "-v", "ON_ERROR_STOP=1", ...args], {
    encoding: "utf8",
  }).trim();
}

test(
  "partitionOf parent/partition/sub-partition copied-trigger parity across repository check, postgresIdempotentInsert(), and live PostgreSQL 18",
  { skip: !compiled },
  async () => {
    const cjs = require("../../index.js");
    const cases = [
      ["catalog-partition-parent-drop-before-pass", "catalog.yml", [], 0],
      ["catalog-partition-parent-drop-before-fail", "catalog.yml", [], 1],
      ["catalog-partition-parent-drop-after-fail", "catalog.yml", [], 1],
      ["catalog-partition-parent-drop-after-pass", "catalog.yml", [], 0],
      ["catalog-partition-parent-create-fail", "catalog.yml", [], 1],
      ["catalog-partition-parent-create-pass", "catalog.yml", [], 0],
      ["catalog-partition-parent-replace-pass", "catalog-replay-safe.yml", ["fn_replay_safe"], 0],
      ["catalog-partition-parent-replace-fail", "catalog-replay-safe.yml", ["fn_replay_safe"], 2],
      [
        "catalog-partition-parent-drop-recreate-fail",
        "catalog-replay-safe.yml",
        ["fn_replay_safe"],
        1,
      ],
      [
        "catalog-partition-parent-drop-recreate-pass",
        "catalog-replay-safe.yml",
        ["fn_replay_safe"],
        0,
      ],
      ["catalog-partition-two-level-fail", "catalog.yml", [], 2],
      ["catalog-partition-two-level-pass", "catalog.yml", [], 0],
      ["catalog-partition-leaf-own-fail", "catalog.yml", [], 1],
      ["catalog-partition-leaf-own-pass", "catalog.yml", [], 0],
    ];
    for (const [fixture, configFile, replaySafeTriggerFunctions, expectedCount] of cases) {
      const root = fixturePath(fixture);
      const repoReport = await cjs.check({ root, config: join(configsRoot, configFile) });
      const catalog = JSON.parse(readFileSync(join(root, "schema.json"), "utf8"));
      const sql = readFileSync(join(root, "sql/001.sql"), "utf8");
      const napiReport = await cjs.postgresIdempotentInsert({
        inputs: [{ fileName: "sql/001.sql", sql }],
        catalog,
        replaySafeTriggerFunctions,
      });
      const expected = normalizeFindings(repoReport.rules);
      assert.equal(expected.length, expectedCount, `${fixture}: ${JSON.stringify(expected)}`);
      assert.deepEqual(normalizeFindings(napiReport.findings), expected, fixture);
      assert.deepEqual(napiReport.diagnostics, [], fixture);
    }

    const adminUrl = process.env.NO_MISTAKES_TEST_POSTGRES_URL;
    if (adminUrl) {
      const dbName = `nm_test_${process.pid}_partition_clones`;
      runPsql(adminUrl, ["-c", `DROP DATABASE IF EXISTS ${dbName} WITH (FORCE)`]);
      runPsql(adminUrl, ["-c", `CREATE DATABASE ${dbName} TEMPLATE template0`]);
      try {
        const url = new URL(adminUrl);
        url.pathname = `/${dbName}`;
        runPsql(url.toString(), [
          "-c",
          [
            "CREATE TABLE fired_log (seq bigserial PRIMARY KEY, fn_name text NOT NULL);",
            "CREATE TABLE scopes (id int PRIMARY KEY);",
            "CREATE FUNCTION fn_stamp_event() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN INSERT INTO fired_log (fn_name) VALUES ('fn_stamp_event'); RETURN NEW; END $$;",
            "CREATE FUNCTION fn_replay_safe() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN INSERT INTO fired_log (fn_name) VALUES ('fn_replay_safe'); RETURN NEW; END $$;",
            "CREATE FUNCTION fn_recreated_unsafe() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN INSERT INTO fired_log (fn_name) VALUES ('fn_recreated_unsafe'); RETURN NEW; END $$;",
            "CREATE FUNCTION fn_parent_stmt() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN INSERT INTO fired_log (fn_name) VALUES ('fn_parent_stmt'); RETURN NULL; END $$;",
            "CREATE FUNCTION fn_leaf_own() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN INSERT INTO fired_log (fn_name) VALUES ('fn_leaf_own'); RETURN NEW; END $$;",
            "CREATE TABLE events (id int NOT NULL, scope_id int, PRIMARY KEY (id)) PARTITION BY RANGE (id);",
            "CREATE TABLE events_2026 PARTITION OF events FOR VALUES FROM (1) TO (1000) PARTITION BY RANGE (id);",
            "CREATE TABLE events_2026_q1 PARTITION OF events_2026 (FOREIGN KEY (scope_id) REFERENCES scopes (id)) FOR VALUES FROM (1) TO (500);",
            "CREATE TABLE events_2026_q2 PARTITION OF events_2026 FOR VALUES FROM (500) TO (1000);",
            "CREATE TRIGGER events_row_guard BEFORE INSERT ON events FOR EACH ROW EXECUTE FUNCTION fn_stamp_event();",
            "CREATE TRIGGER events_stmt_guard BEFORE INSERT ON events FOR EACH STATEMENT EXECUTE FUNCTION fn_parent_stmt();",
            "CREATE TRIGGER z_events_2026_q1_own_guard BEFORE INSERT ON events_2026_q1 FOR EACH ROW EXECUTE FUNCTION fn_leaf_own();",
          ].join("\n"),
        ]);
        process.env.NM_PARTITION_PARITY_DB_URL = url.toString();
        const liveCatalog = await cjs.generatePostgresCatalog({
          connectionEnv: "NM_PARTITION_PARITY_DB_URL",
          schema: "public",
          coverage: "complete",
        });
        assert.ok(liveCatalog.tables.events.triggers.events_row_guard);
        assert.ok(liveCatalog.tables.events.triggers.events_stmt_guard);
        assert.ok(liveCatalog.tables.events_2026.triggers.events_row_guard);
        assert.equal(liveCatalog.tables.events_2026.triggers.events_stmt_guard, undefined);
        assert.ok(liveCatalog.tables.events_2026_q1.triggers.events_row_guard);
        assert.equal(liveCatalog.tables.events_2026_q1.triggers.events_stmt_guard, undefined);
        assert.ok(liveCatalog.tables.events_2026_q1.triggers.z_events_2026_q1_own_guard);

        const steps = [
          [
            "INSERT INTO events_2026_q1 (id) VALUES (1) ON CONFLICT (id) DO NOTHING;",
            ["fn_leaf_own", "fn_stamp_event"],
          ],
          [
            "CREATE OR REPLACE TRIGGER events_row_guard BEFORE INSERT ON events FOR EACH ROW EXECUTE FUNCTION fn_replay_safe();",
            null,
          ],
          [
            "INSERT INTO events_2026 (id) VALUES (501) ON CONFLICT (id) DO NOTHING;",
            ["fn_replay_safe"],
          ],
          ["DROP TRIGGER events_row_guard ON events;", null],
          [
            "INSERT INTO events_2026_q1 (id) VALUES (2) ON CONFLICT (id) DO NOTHING;",
            ["fn_leaf_own"],
          ],
          ["DROP TRIGGER z_events_2026_q1_own_guard ON events_2026_q1;", null],
          ["INSERT INTO events_2026_q1 (id) VALUES (3) ON CONFLICT (id) DO NOTHING;", []],
          [
            "CREATE TRIGGER events_row_guard BEFORE INSERT ON events FOR EACH ROW EXECUTE FUNCTION fn_recreated_unsafe();",
            null,
          ],
          [
            "INSERT INTO events_2026_q1 (id) VALUES (4) ON CONFLICT (id) DO NOTHING;",
            ["fn_recreated_unsafe"],
          ],
          [
            "INSERT INTO events (id) VALUES (5) ON CONFLICT (id) DO NOTHING;",
            ["fn_parent_stmt", "fn_recreated_unsafe"],
          ],
        ];
        const liveTimeline = await cjs.postgresIdempotentInsert({
          catalog: liveCatalog,
          replaySafeTriggerFunctions: ["fn_replay_safe"],
          inputs: [{ fileName: "001.sql", sql: steps.map(([stmt]) => stmt).join("\n") }],
        });
        assert.deepEqual(
          liveTimeline.findings.map((f) => [f.line, f.message]),
          [
            [1, "001.sql:1: BEFORE INSERT trigger fn_stamp_event fires before conflict checks"],
            [5, "001.sql:5: BEFORE INSERT trigger fn_leaf_own fires before conflict checks"],
            [
              9,
              "001.sql:9: BEFORE INSERT trigger fn_recreated_unsafe fires before conflict checks",
            ],
            [10, "001.sql:10: statement-level trigger fn_parent_stmt fires on every replay"],
          ],
        );
        for (const [stmt, expectedReplayFirings] of steps) {
          runPsql(url.toString(), ["-c", stmt]);
          if (expectedReplayFirings !== null) {
            const actual = runPsql(url.toString(), [
              "-c",
              `TRUNCATE fired_log; ${stmt} SELECT coalesce(string_agg(fn_name, ',' ORDER BY fn_name), '') FROM fired_log;`,
            ]);
            assert.deepEqual(actual ? actual.split(",") : [], expectedReplayFirings, stmt);
          }
        }
      } finally {
        delete process.env.NM_PARTITION_PARITY_DB_URL;
        runPsql(adminUrl, ["-c", `DROP DATABASE IF EXISTS ${dbName} WITH (FORCE)`]);
      }
    }
  },
);
