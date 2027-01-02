const assert = require("node:assert/strict");
const { readFileSync } = require("node:fs");
const { join } = require("node:path");
const test = globalThis.test || require("node:test").test;
const compiled = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH?.endsWith(".node");
const repository = join(__dirname, "../../..");

test(
  "compiled executor options preserve defaults and reject conflicting lists",
  { skip: !compiled },
  async () => {
    const cjs = require("../index.js");
    const esm = await import("../index.mjs");
    const source = readFileSync(
      join(repository, "fixtures/config/postgres-executor-names/source.ts"),
      "utf8",
    );
    const base = { sources: [{ fileName: "source.ts", source }], importSpecifier: "@example/db" };
    for (const api of [cjs, esm]) {
      for (const [options, count] of [
        [{ executorNames: ["run"] }, 1],
        [{ extraExecutorNames: ["run"] }, 4],
        [{ extraExecutorNames: [] }, 3],
        [{ excludeExecutorNames: ["read"] }, 2],
        [{ extraExecutorNames: ["run"], excludeExecutorNames: ["read"] }, 3],
        [{ executorNames: ["run"], excludeExecutorNames: ["run"] }, 0],
      ]) {
        const pending = api.extractExecutedPostgresSql({ ...base, ...options });
        assert.equal(typeof pending.then, "function");
        assert.equal((await pending).length, count);
      }
      await assert.rejects(
        api.extractExecutedPostgresSql({ ...base, executorNames: [], extraExecutorNames: [] }),
        /executorNames and extraExecutorNames cannot both be set/,
      );
    }
  },
);

test(
  "compiled check exposes non-failing omitted executor warnings in CJS and ESM",
  { skip: !compiled },
  async () => {
    const cjs = require("../index.js");
    const esm = await import("../index.mjs");
    const root = join(repository, "fixtures/check/postgres-executor-names");
    for (const config of ["warning-only", "project-override"]) {
      const options = { root, config: join(root, `${config}.yml`) };
      const report = await cjs.check(options);
      assert.deepEqual(await esm.check(options), report);
      assert.deepEqual(report.rules, []);
      assert.equal(report.warnings.length, 1);
      assert.match(report.warnings[0], /executorNames.*`read`.*annotated.ts:2.*extraExecutorNames/);
    }
  },
);

test("SQL output facts preserve the executor-only response", { skip: !compiled }, async () => {
  const source = readFileSync(join(repository, "fixtures/node-api/sql-outputs/source.ts"), "utf8");
  const options = {
    sources: [{ fileName: "source.ts", source }],
    importSpecifier: "db",
    executorNames: ["run"],
    trustedSqlTags: [{ module: "db", name: "tag" }],
  };
  const helpers = [{ module: "lib", name: "a" }];
  for (const api of [require("../index.js"), await import("../index.mjs")]) {
    const defaults = await api.extractExecutedPostgresSql(options);
    assert.deepEqual(defaults, [
      {
        fileName: "source.ts",
        line: 7,
        annotation: null,
        sqlText: "SELECT 3sql_placeholder_1",
        complete: false,
        onlyValuePlaceholders: false,
        kind: "dynamic",
        incompleteReason: "unresolved-sql-fragment",
        access: "read",
      },
    ]);
    const pending = api.extractExecutedPostgresSql({ ...options, sqlOutputs: { helpers } });
    assert.equal(typeof pending.then, "function");
    const { statements, sqlOutputs } = await pending;
    assert.deepEqual(statements, defaults);
    assert.deepEqual(
      sqlOutputs.slice(0, 4).map((row) => row.helpers),
      [helpers, [], helpers, helpers],
    );
    assert.equal(sqlOutputs[3].sqlText, defaults[0].sqlText);
    assert.equal(sqlOutputs[4].kind, "exported");
    assert.equal(sqlOutputs[4].complete, true);
    assert.equal(sqlOutputs[4].sqlText, "SELECT 4");
    await assert.rejects(
      api.extractExecutedPostgresSql({
        ...options,
        sqlOutputs: { helpers: [{ module: "", name: "a" }] },
      }),
      /sqlOutputs.helpers requires nonempty module and name/,
    );
  }
});

test(
  "SQL outputs keep helpers across sequences, calls and throws",
  { skip: !compiled },
  async () => {
    const { extractExecutedPostgresSql } = require("../index.js");
    const source = readFileSync(join(repository, "fixtures/node-api/sql-outputs/order.ts"), "utf8");
    const options = {
      sources: [{ fileName: "order.ts", source }],
      importSpecifier: "db",
      executorNames: ["run"],
      trustedSqlTags: [{ module: "db", name: "tag" }],
    };
    const a = { module: "lib", name: "a" };
    const b = { module: "lib", name: "b" };
    const defaults = await extractExecutedPostgresSql(options);
    assert.deepEqual(defaults, [
      {
        fileName: "order.ts",
        line: 10,
        annotation: null,
        sqlText: "SELECT 7",
        complete: true,
        onlyValuePlaceholders: false,
        kind: "inline",
        incompleteReason: null,
        access: "read",
      },
    ]);
    const { statements, sqlOutputs } = await extractExecutedPostgresSql({
      ...options,
      sqlOutputs: { helpers: [a, b] },
    });
    assert.deepEqual(statements, defaults);
    assert.deepEqual(
      sqlOutputs.map(({ kind, complete, helpers }) => [kind, complete, helpers]),
      [
        ["returned", false, [a]],
        ["returned", false, [a]],
        ["pushed", false, [a]],
        ["returned", false, [a, b]],
        ["returned", false, [a]],
        ["exported", false, [a]],
        ["executed", true, []],
      ],
    );
  },
);

test(
  "SQLStatement parameters and text projections retain helper provenance",
  { skip: !compiled },
  async () => {
    const { extractExecutedPostgresSql } = require("../index.js");
    const h = { module: "./helpers.mts", name: "h" };
    async function outputs(fileName) {
      const source = readFileSync(
        join(repository, "fixtures/sql-outputs/append", fileName),
        "utf8",
      );
      const options = {
        sources: [{ fileName, source }],
        importSpecifier: "db",
        executorNames: ["read"],
        trustedSqlTags: [{ module: "sql-template-strings", name: "default" }],
      };
      const report = await extractExecutedPostgresSql({ ...options, sqlOutputs: { helpers: [h] } });
      assert.deepEqual(report.statements, await extractExecutedPostgresSql(options));
      return report.sqlOutputs.map(({ kind, start, end, helpers, incompleteReason, complete }) => {
        assert.equal(complete, false);
        assert.ok(incompleteReason);
        return [kind, source.slice(start, end), helpers];
      });
    }
    assert.deepEqual(await outputs("demo.mts"), [
      ["appended", "h()", [h]],
      ["executed", "read(q.text, q.values)", [h]],
    ]);
    assert.deepEqual(await outputs("edges.mts"), [
      ["executed", "read(`WITH x AS (${alias.text}) SELECT * FROM x`)", [h]],
      ["executed", "read(q?.text)", []],
      ["executed", "read(flag ? q.text : 'SELECT 2')", [h]],
      ["executed", "read(q.values)", []],
      ["executed", "read(changed.text)", []],
      ["appended", "fragment()", [h]],
      ["appended", "fragment()", [h]],
      ["appended", "fragment()", [h]],
      ["appended", "fragment()", []],
    ]);
  },
);
