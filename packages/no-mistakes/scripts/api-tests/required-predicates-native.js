const { assert, test, join, repositoryRoot } = require("./context");

test(
  "async checks preserve existing predicates and report unmatched reads",
  {
    skip: !process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH?.endsWith(".node"),
  },
  async () => {
    const { check, analyzeProject } = require("../../index.js");
    const root = join(
      repositoryRoot,
      "test-cases/rules/postgres-required-predicates/fixture/key-matches",
    );
    const options = (mode) => ({ root, config: join(root, mode + ".yml") });
    const before = await check(options("off"));
    const pending = check(options("on"));
    assert.ok(pending instanceof Promise);
    const report = await pending;
    const matches = report.rules.filter((rule) => rule.message.includes("must match"));
    assert.deepEqual(
      matches.map((rule) => rule.line),
      [2, 3, 4],
    );
    assert.deepEqual(
      report.rules.filter((rule) => !matches.includes(rule)),
      before.rules,
    );
    const batch = await analyzeProject({ ...options("on"), reports: [{ type: "check" }] });
    assert.deepEqual(batch.reports[0].result, report);
    await assert.rejects(check(options("invalid")), /requireMatches.sourceColumn/);
  },
);
