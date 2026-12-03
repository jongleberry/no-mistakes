const { test } = require("node:test");
const assert = require("node:assert/strict");
const { filterArgs, shards } = require("./rust-coverage-partition.cjs");

test("weighted coverage shards assign every active test once and separate expensive tests", () => {
  const inventory = {
    "rust-suites": {
      fixtures: { testcases: { a: {}, b: {}, c: {}, d: {}, omitted: { ignored: true } } },
      "fixtures::other": { testcases: { a: {}, b: {} } },
    },
  };
  const weights = { "fixtures a": 100, "fixtures b": 100 };
  const plan = shards(inventory, 2, weights, 1);
  assert.deepEqual(
    plan.map(({ cost }) => cost),
    [102, 102],
  );
  assert.deepEqual(plan.flatMap(({ cases }) => cases.map(({ id }) => id)).sort(), [
    "fixtures a",
    "fixtures b",
    "fixtures c",
    "fixtures d",
    "fixtures::other a",
    "fixtures::other b",
  ]);
  const reversed = {
    "rust-suites": Object.fromEntries(Object.entries(inventory["rust-suites"]).reverse()),
  };
  assert.deepEqual(shards(reversed, 2, weights, 1), plan);
});

test("filter arguments match a whole test name within the selected binary", () => {
  assert.deepEqual(
    filterArgs([
      { binary: "fixtures::other", name: "example::case[0]/child" },
      { binary: "fixtures::other", name: "example::case[1]" },
    ]),
    [
      "--filterset",
      String.raw`binary_id(=fixtures::other) & test(/^(?:example::case\[0\]\/child|example::case\[1\])$/)`,
    ],
  );
});
