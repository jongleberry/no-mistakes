const {
  assert,
  indexPath,
  join,
  planningFixturePath,
  readFileSync,
  repositoryRoot,
  test,
} = require("./context");

const compiled = Boolean(process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH?.endsWith(".node"));
const root = join(repositoryRoot, "test-cases/node-api/option-effects/fixture");

test("two saved plans are rejected alone and in a batch", { skip: !compiled }, async () => {
  const api = require(indexPath);
  const planJson = JSON.parse(readFileSync(planningFixturePath, "utf8"));
  const both = { plan: planningFixturePath, planJson };
  for (const [type, options] of [
    ["testsComment", both],
    ["testsGraph", both],
    ["testsGraphMermaid", both],
    ["testsWhy", { ...both, test: "a.test.ts" }],
  ]) {
    const expected = /pass only one of `plan` and `planJson`/;
    await assert.rejects(api[type](options), expected, type);
    await assert.rejects(api.analyzeProject({ root, reports: [{ type, ...options }] }), expected);
  }
});

test(
  "config selects the same routes and jobs alone and in a batch",
  { skip: !compiled },
  async () => {
    const api = require(indexPath);
    const config = "explicit.yml";
    const { reports } = await api.analyzeProject({
      root,
      config,
      reports: [{ type: "queueEdges" }, { type: "serverRouteList" }],
    });
    const edges = await api.queueEdges({ root, config });
    const routes = await api.serverRouteList({ root, config });
    assert.deepEqual(reports[0].result, edges);
    assert.deepEqual(reports[1].result, routes);
    assert.notDeepEqual(edges, await api.queueEdges({ root }));
    assert.notDeepEqual(routes, await api.serverRouteList({ root }));
  },
);

test("an option without an effect is rejected by name", { skip: !compiled }, async () => {
  const api = require(indexPath);
  await assert.rejects(
    api.serverRouteList({ root, depth: 1, timeout: 60 }),
    /unknown field `depth` for `serverRouteList`, expected one of `config`, `files`/,
  );
  await assert.rejects(
    api.analyzeProject({ root, reports: [{ type: "reactAnalyze", depth: 1 }] }),
    /unknown field `depth` for `reactAnalyze`/,
  );
});
