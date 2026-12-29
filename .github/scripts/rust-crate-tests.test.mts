import assert from "node:assert/strict";
import { test } from "node:test";
import {
  buildCargoTestArgs,
  rulesGroupJobs,
  runRulesCrateTests,
  selectedRuleCrates,
} from "./rust-crate-tests.mts";

test("rulesGroupJobs excludes analysis and invocation steps", () => {
  const ids = rulesGroupJobs().map(({ stepId }) => stepId);
  assert.ok(!ids.includes("ts-facts"));
  assert.ok(!ids.includes("postgres"));
  assert.ok(!ids.includes("invocation"));
  assert.ok(ids.includes("rule-kernel"));
  assert.ok(ids.includes("actions-rules"));
  assert.ok(ids.includes("queues-rules"));
  assert.ok(ids.includes("tsconfig-gate"));
  assert.ok(ids.includes("testing-rules"));
  assert.ok(ids.includes("dynamodb"));
});

test("selectedRuleCrates returns empty and skips cargo when nothing is required", () => {
  const calls = [];
  const status = runRulesCrateTests({ GITHUB_EVENT_NAME: "pull_request" }, (...args) => {
    calls.push(args);
    return { status: 0 };
  });
  assert.equal(status, 0);
  assert.equal(calls.length, 0);
});

test("selectedRuleCrates excludes actions-rules on merge_group and unifies the rest", () => {
  const env = {
    GITHUB_EVENT_NAME: "merge_group",
    ACTIONS_RULES_REQUIRED: "true",
    RULE_KERNEL_REQUIRED: "true",
    QUEUES_RULES_REQUIRED: "true",
    TSCONFIG_GATE_REQUIRED: "true",
  };
  assert.deepEqual(selectedRuleCrates(env), [
    "no-mistakes-config",
    "no-mistakes-queue-engine",
    "no-mistakes-rule-kernel",
    "no-mistakes-rules-queues",
    "no-mistakes-rules-tsconfig-gate",
  ]);
  const calls = [];
  const status = runRulesCrateTests(env, (cmd, args) => {
    calls.push([cmd, args]);
    return { status: 0 };
  });
  assert.equal(status, 0);
  assert.deepEqual(calls, [
    [
      "cargo",
      buildCargoTestArgs([
        "no-mistakes-config",
        "no-mistakes-queue-engine",
        "no-mistakes-rule-kernel",
        "no-mistakes-rules-queues",
        "no-mistakes-rules-tsconfig-gate",
      ]),
    ],
  ]);
});

test("selectedRuleCrates includes actions-rules on pull_request", () => {
  const crates = selectedRuleCrates({
    GITHUB_EVENT_NAME: "pull_request",
    ACTIONS_RULES_REQUIRED: "true",
    COMPLEXITY_REQUIRED: "true",
  });
  assert.deepEqual(crates, [
    "no-mistakes-actions-engine",
    "no-mistakes-metrics",
    "no-mistakes-rules-actions",
    "no-mistakes-rules-quality",
  ]);
});

test("selectedRuleCrates ignores analysis and invocation flags", () => {
  assert.deepEqual(
    selectedRuleCrates({
      GITHUB_EVENT_NAME: "pull_request",
      TS_FACTS_REQUIRED: "true",
      POSTGRES_REQUIRED: "true",
      INVOCATION_REQUIRED: "true",
      NAPI_REQUIRED: "true",
    }),
    [],
  );
});
