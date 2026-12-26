const assert = require("node:assert/strict");
const { readFileSync } = require("node:fs");
const { join } = require("node:path");
const test = globalThis.test || require("node:test").test;
const compiled = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH?.endsWith(".node");

test(
  "UNNEST reads and bindings agree in single and batch reports",
  { skip: !compiled },
  async () => {
    const api = require("../../index.js");
    const sql = readFileSync(
      join(__dirname, "../../../../fixtures/postgres-facts/source/unnest.sql"),
      "utf8",
    );
    const facts = await api.parsePostgresSql({ sql });
    assert.deepEqual(await api.parsePostgresSql([{ sql }]), [facts]);
    assert.deepEqual(facts.diagnostics, []);
    const queries = facts.statements.map((s) => s.query);
    assert.deepEqual(
      queries.map((q) => q.complete),
      [true, true, true, false],
    );
    const [simple, joined, cte] = queries;
    assert.equal(simple.relations[0].kind, "unnest");
    assert.equal(simple.relations[0].alias.identity, "ids");
    const ids = joined.relations.find((r) => r.kind === "unnest");
    const posts = joined.relations.find((r) => r.name?.sql === "orchard_posts");
    assert.notEqual(posts.scopeId, ids.scopeId);
    assert.equal(joined.equalities[0].right.relationId, ids.id);
    const picks = cte.relations.find((r) => r.kind === "unnest");
    assert.equal(picks.withOrdinality, true);
    assert.deepEqual(
      picks.columnAliases.map((c) => c.identity),
      ["id", "label", "pos"],
    );
  },
);
