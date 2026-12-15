import { test } from "node:test";
import assert from "node:assert/strict";
import { checkTimingKeys, filterArgs, listedRunArgs, shards } from "./rust-coverage-partition.mts";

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

test("timings must match the exact Nextest binary and test in the selected packages", () => {
  const inventory = {
    "rust-suites": {
      core: { testcases: { "new::case": {}, added: {} } },
      "core::suite": { testcases: { "old::case": {} } },
    },
  };
  const weights = { "core new::case": 100, "core::suite old::case": 200, "other case": 300 };
  checkTimingKeys(inventory, weights, ["core"]);
  assert.throws(() => checkTimingKeys(inventory, { malformed: 1 }, ["core"]), /malformed/);
  assert.throws(() => checkTimingKeys(inventory, weights, null), /other case/);
  assert.throws(
    () =>
      checkTimingKeys(inventory, { "core old::case": 100, "core::removed case": 200 }, ["core"]),
    /rust-coverage-timings.json:\ncore old::case\ncore::removed case/,
  );
});

test("listed archives reject stale recorded tests before selecting hash or weighted runs", () => {
  const inventory = { "rust-suites": { fixtures: { testcases: { added: {} } } } };
  const run = () => ({ status: 0, stdout: JSON.stringify(inventory) });
  const select = (group, packages) =>
    listedRunArgs(
      "tests.tar.zst",
      { group, packages, target: "coverage/target", workspace: "repo" },
      1,
      1,
      {},
      "hash:1/1",
      run,
    );
  for (const group of [undefined, "lib", "integration"]) {
    assert.throws(() => select(group, ["no-mistakes"]), /rust-coverage-timings.json/);
    const args = select(group, ["fixtures"]);
    assert.deepEqual(
      args.slice(-2),
      group
        ? ["--filterset", "binary_id(=fixtures) & test(/^(?:added)$/)"]
        : ["--partition", "hash:1/1"],
    );
  }
});

test("listedRunArgs passes CARGO_TEST_PLAN_FILTER, skips timing check on subset, and handles small/empty counts", () => {
  const subsetInventory = {
    "rust-suites": {
      no_mistakes: {
        testcases: {
          only_one: { "filter-match": { status: "matches" } },
          excluded_by_expr: { "filter-match": { status: "mismatch", reason: "expression" } },
          skip_me: { ignored: true, "filter-match": { status: "matches" } },
        },
      },
    },
  };
  const emptyInventory = {
    "rust-suites": {
      no_mistakes: {
        testcases: {
          excluded_by_expr: { "filter-match": { status: "mismatch", reason: "expression" } },
          skip_me: { ignored: true, "filter-match": { status: "matches" } },
        },
      },
    },
  };
  const calls = [];
  const run = (_cmd, args) => {
    calls.push(args);
    return { status: 0, stdout: JSON.stringify(subsetInventory) };
  };
  const args = listedRunArgs(
    "tests.tar.zst",
    { group: "lib", packages: null, target: "coverage/target", workspace: "repo" },
    1,
    2,
    { CARGO_TEST_PLAN_FILTER: "!package(=no-mistakes) | (binary_id(=no-mistakes) & (test(/^only_one$/)))" },
    "hash:1/2",
    run,
  );
  assert.ok(calls[0].includes("--filterset"));
  assert.deepEqual(args.slice(-2), ["--filterset", "binary_id(=no_mistakes) & test(/^(?:only_one)$/)"]);

  const excessShard = listedRunArgs(
    "tests.tar.zst",
    { group: "lib", packages: null, target: "coverage/target", workspace: "repo" },
    2,
    2,
    { CARGO_TEST_PLAN_FILTER: "test(/^only_one$/)" },
    "hash:2/2",
    run,
  );
  assert.equal(excessShard, null);

  const emptyShard = listedRunArgs(
    "tests.tar.zst",
    { group: "lib", packages: null, target: "coverage/target", workspace: "repo" },
    1,
    2,
    { CARGO_TEST_PLAN_FILTER: "test(/^none$/)" },
    "hash:1/2",
    () => ({ status: 0, stdout: JSON.stringify(emptyInventory) }),
  );
  assert.equal(emptyShard, null);
});
