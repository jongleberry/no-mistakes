const assert = require("node:assert/strict");
const { readFileSync } = require("node:fs");
const { join } = require("node:path");
const test = globalThis.test || require("node:test").test;
const compiled = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH?.endsWith(".node");
const fixtureRoot = join(__dirname, "..", "..", "..", "fixtures", "postgres-facts", "source");

function shape(occurrences) {
  return occurrences.map((occurrence) => {
    const nested = shape(occurrence.occurrences);
    return nested.length === 0 ? occurrence.kind : `${occurrence.kind}(${nested.join(",")})`;
  });
}

const CASES = [
  {
    name: "utility",
    sql: "DO $$ BEGIN CREATE TYPE x AS ENUM ('a'); END $$;",
    complete: true,
    shape: ["utility"],
  },
  {
    name: "raise between creates",
    sql: "DO $$ BEGIN CREATE TABLE a(id int); RAISE NOTICE 'x'; CREATE TABLE b(id int); END $$;",
    complete: true,
    shape: ["utility", "controlFlow", "utility"],
    statements: 2,
  },
  {
    name: "control flow",
    sql: "DO $$ BEGIN IF (SELECT COUNT(*) FROM t) > 0 THEN RAISE EXCEPTION 'bad'; END IF; END $$;",
    complete: true,
    shape: ["controlFlow(controlFlow)"],
    statements: 0,
  },
  {
    name: "create beside unknown loop",
    sql: "DO $$ BEGIN CREATE TABLE a(id int); LOOP SELECT 1; END LOOP; END $$;",
    complete: false,
    shape: ["utility", "controlFlow(unknown)"],
    statements: 1,
    diagnostic: /Unsupported procedural occurrence/,
  },
  {
    name: "create beside dynamic loop",
    sql: "DO $$ BEGIN CREATE TABLE a(id int); LOOP EXECUTE format('SELECT 1'); END LOOP; END $$;",
    complete: false,
    shape: ["utility", "controlFlow(dynamicExecute)"],
    statements: 1,
    diagnostic: /Dynamic EXECUTE is unknown/,
  },
  {
    name: "create beside loop dml",
    sql: "DO $$ BEGIN CREATE TABLE a(id int); FOR i IN 1..2 LOOP INSERT INTO a VALUES (i); END LOOP; END $$;",
    complete: false,
    shape: ["utility", "controlFlow(dml)"],
    statements: 1,
    diagnostic: /not an executed statement/,
  },
  {
    name: "loop dml",
    sql: "DO $$ BEGIN FOR i IN 1..2 LOOP INSERT INTO t(id) VALUES (i); END LOOP; END $$;",
    complete: false,
    shape: ["controlFlow(dml)"],
    statements: 0,
    diagnostic: /not an executed statement/,
  },
  {
    name: "dynamic execute",
    sql: "DO $$ BEGIN EXECUTE format('INSERT INTO t(id) VALUES (%s)', 1); END $$;",
    complete: false,
    shape: ["dynamicExecute"],
  },
  {
    name: "labeled loop",
    sql: "DO $$ BEGIN <<retry>> LOOP NULL; END LOOP retry; END $$;",
    complete: false,
    shape: ["controlFlow(unknown)"],
    statements: 0,
    diagnostic: /Unsupported procedural occurrence/,
  },
];

test(
  "compiled native CJS and ESM distinguish procedural occurrence kinds",
  { skip: !compiled },
  async () => {
    const cjs = require("../index.js");
    const esm = await import("../index.mjs");
    for (const entry of CASES) {
      const input = { sql: entry.sql, fileName: `${entry.name}.sql` };
      const pending = cjs.parsePostgresSql(input);
      assert.equal(typeof pending.then, "function");
      const facts = await pending;
      assert.deepEqual(await esm.parsePostgresSql(input), facts);
      assert.deepEqual(facts.diagnostics, []);
      const block = facts.statements[0].block;
      assert.equal(facts.statements[0].kind, "doBlock");
      assert.equal(block.complete, entry.complete, entry.name);
      assert.deepEqual(shape(block.occurrences), entry.shape, entry.name);
      if (entry.statements !== undefined) {
        assert.equal(block.statements.length, entry.statements, entry.name);
      }
      if (entry.diagnostic) {
        assert.match(block.diagnostics.map((item) => item.message).join("\n"), entry.diagnostic);
      }
      for (const occurrence of block.occurrences) {
        const text = entry.sql.slice(occurrence.span.start.offset, occurrence.span.end.offset);
        assert.ok(text.length > 0, entry.name);
        assert.ok(occurrence.span.start.offset < occurrence.span.end.offset);
      }
    }
  },
);

test(
  "parsePostgresSql exposes decodedBody across encodings, branches, repeats, Unicode, and dynamic EXECUTE",
  { skip: !compiled },
  async () => {
    const cjs = require("../index.js");
    const esm = await import("../index.mjs");
    const sql = readFileSync(join(fixtureRoot, "procedural-decoded-body.sql"), "utf8");
    const input = { sql, fileName: "procedural-decoded-body.sql" };
    const facts = await cjs.parsePostgresSql(input);
    assert.deepEqual(await esm.parsePostgresSql(input), facts);
    assert.deepEqual(facts.diagnostics, []);
    assert.equal(facts.statements.length, 11);
    assert.equal(Object.hasOwn(facts.statements[0], "decodedBody"), false);

    const single = facts.statements[1].block;
    assert.equal(single.bodyEncoding, "singleQuoted");
    const singleStmt = single.statements[0];
    assert.equal(singleStmt.sql, "EXECUTE ''SELECT 1'';");
    assert.deepEqual(singleStmt.decodedBody, {
      span: { start: { offset: 6, line: 1, column: 7 }, end: { offset: 25, line: 1, column: 26 } },
      sql: "EXECUTE 'SELECT 1';",
    });
    assert.equal(singleStmt.execute.decodedSql, "SELECT 1");
    assert.equal(Object.hasOwn(singleStmt.execute.statements[0], "decodedBody"), false);

    const escaped = facts.statements[2].block;
    assert.equal(escaped.bodyEncoding, "escapedString");
    assert.equal(escaped.statements[0].sql, "EXECUTE \\'SELECT 1\\';");
    assert.equal(escaped.statements[0].decodedBody.sql, "EXECUTE 'SELECT 1';");
    assert.equal(escaped.statements[0].decodedBody.span.start.line, 2);
    assert.equal(escaped.statements[1].decodedBody.sql, "EXECUTE 'SELECT 2';");
    assert.equal(escaped.statements[1].decodedBody.span.start.line, 3);

    const dollar = facts.statements[3].block;
    assert.equal(dollar.bodyEncoding, "dollarQuoted");
    assert.equal(dollar.statements[0].decodedBody.sql, "EXECUTE 'SELECT 1';");
    assert.equal(dollar.statements[0].decodedBody.span.start.offset, 7);

    const cond = facts.statements[4].block.statements[0];
    assert.equal(cond.branches[0].statements[0].decodedBody.sql, "EXECUTE 'SELECT 1';");
    const inner = cond.branches[0].statements[1];
    assert.equal(inner.branches[0].statements[0].decodedBody.sql, "EXECUTE 'SELECT 2';");
    assert.equal(inner.branches[1].statements[0].decodedBody.sql, "EXECUTE 'SELECT 3';");

    const repeated = facts.statements[5].block.statements;
    assert.equal(repeated[0].decodedBody.sql, "EXECUTE 'SELECT 1';");
    assert.equal(repeated[1].decodedBody.sql, "EXECUTE 'SELECT 1';");
    assert.ok(repeated[0].decodedBody.span.end.offset < repeated[1].decodedBody.span.start.offset);

    const unicodeStmt = facts.statements[6].block.statements[0];
    assert.equal(unicodeStmt.decodedBody.sql, "EXECUTE 'SELECT 1';");
    assert.equal(unicodeStmt.decodedBody.span.start.offset, 18);
    assert.equal(unicodeStmt.decodedBody.span.start.column, 18);

    const dynamicSingle = facts.statements[7].block;
    assert.equal(dynamicSingle.complete, false);
    assert.equal(dynamicSingle.occurrences[0].kind, "dynamicExecute");
    assert.equal(dynamicSingle.statements[0].kind, "other");
    assert.equal(dynamicSingle.statements[0].decodedBody.sql, "EXECUTE format('SELECT %s', 1);");

    const dynamicEscaped = facts.statements[8].block;
    assert.equal(dynamicEscaped.bodyEncoding, "escapedString");
    assert.equal(dynamicEscaped.complete, false);
    assert.equal(dynamicEscaped.statements[0].kind, "other");
    assert.equal(dynamicEscaped.statements[0].decodedBody.sql, "EXECUTE v_sql;");

    const unsupportedSql = readFileSync(
      join(fixtureRoot, "procedural-decoded-body-unsupported.sql"),
      "utf8",
    );
    const unsupported = await cjs.parsePostgresSql({
      sql: unsupportedSql,
      fileName: "procedural-decoded-body-unsupported.sql",
    });
    assert.equal(unsupported.diagnostics.length, 4);
    assert.equal(unsupported.statements.length, 2);
    assert.equal(unsupported.statements[0].block.complete, false);
    assert.equal(Object.hasOwn(unsupported.statements[1], "decodedBody"), false);
  },
);
