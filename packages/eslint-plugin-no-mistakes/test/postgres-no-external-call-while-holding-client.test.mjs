// no-mistakes-disable-file test-correspondence: ESLint rule implementation lives in src/rules/postgres-no-external-call-while-holding-client.js
import tsParser from "@typescript-eslint/parser";
import { expect, it } from "vitest";
import { snapshotDocument, snapshotSuite } from "./diagnostic-snapshot.mjs";
import { fixture, messages, plugin } from "./helpers.mjs";

const rule = "postgres-no-external-call-while-holding-client";
const languageOptions = { ecmaVersion: 2024, sourceType: "module" };
const configured = [
  {
    allowModules: ["@example/logger"],
    allowReceivers: ["audit"],
    extraModules: ["@example/pg"],
    externalModules: ["@example/metrics", "@example/logger"],
    poolFactories: ["createPool"],
    transactionHelpers: ["withTransaction"],
  },
];

function externalCase(name, options) {
  return {
    code: fixture(`${rule}/${name}`),
    filename: `${rule}/${name}`,
    options,
    ...(name.endsWith(".ts")
      ? { languageOptions: { parser: tsParser } }
      : name.endsWith(".cjs")
        ? { languageOptions: { sourceType: "script" } }
        : {}),
  };
}

it("snapshots awaited calls outside Postgres while a client is held", async () => {
  const suite = {
    valid: [
      externalCase("client-query.js"),
      externalCase("after-release.js"),
      externalCase("return-fetch.js"),
      externalCase("console-log.js"),
      externalCase("imported-helper.js"),
      externalCase("pool-query.js"),
      externalCase("before-connect.js"),
      externalCase("suppressed.js"),
      externalCase("disabled-file.js"),
      externalCase("imported-factory.js"),
      externalCase("extra-module.ts"),
      externalCase("metrics-module.js"),
      externalCase("allowed-module.js", configured),
      externalCase("allowed-receiver.js", configured),
      externalCase("batch-all.js"),
      externalCase("array-fetch.js"),
      externalCase("shadowed-promise.js"),
      externalCase("local-global-this.js"),
      externalCase("helper-pool-connect.js"),
      externalCase("allowed-queue-helper.js", [{ allowReceivers: ["queue"] }]),
      externalCase("allowed-queue-argument.js", [{ allowReceivers: ["queue"] }]),
      externalCase("allowed-callback.js", [{ allowReceivers: ["queue"] }]),
      externalCase("imported-callback.js"),
      externalCase("other-callee.js"),
      externalCase("pass-pool.js"),
      externalCase("self-invoke.js"),
      externalCase("sequence-query.js"),
      externalCase("sequence-array-discard.js"),
      externalCase("logical-and-left.js"),
      externalCase("helper-release-before-fetch.js"),
      externalCase("stored-promise-after-release.js"),
      externalCase("helper-release-param-before-fetch.js"),
      externalCase("local-object-apply-noop.js"),
      externalCase("ts-this-param-release.ts"),
      externalCase("commonjs-shadowed-require.cjs"),
      externalCase("unknown-callee.js"),
      externalCase("pass-unknown.js"),
      externalCase("untyped-parameter.js"),
      externalCase("allowed-receiver.js"),
      externalCase("reassigned-param-call.js"),
      externalCase("earlier-helper-stored-promise.js"),
      externalCase("callback-member.js"),
      externalCase("generator-iife-return.js"),
      externalCase("callback-bind-member.js"),
      externalCase("helper-uncertain-stored-local.js"),
    ],
    invalid: [
      externalCase("fetch-held.js"),
      externalCase("assign-fetch.js"),
      externalCase("global-this-fetch.js"),
      externalCase("paren-then.js"),
      externalCase("helper-redis-connect.js"),
      externalCase("allowed-queue-and-redis.js", [{ allowReceivers: ["queue"] }]),
      externalCase("allowed-queue-argument-redis.js", [{ allowReceivers: ["queue"] }]),
      externalCase("return-await-fetch.js"),
      externalCase("queue-add.js"),
      externalCase("redis-set.js"),
      externalCase("promise-all.js"),
      externalCase("promise-all-as-const.ts"),
      externalCase("promise-any.js"),
      externalCase("invoke-fetch.js"),
      externalCase("callback-queue.js"),
      externalCase("callback-queue-wrapper.js"),
      externalCase("recursive-queue.js"),
      externalCase("iife-fetch.js"),
      externalCase("call-callee.js"),
      externalCase("nested-connect.js"),
      externalCase("nested-callback.js"),
      externalCase("nested-external.js"),
      externalCase("pass-fetch.js"),
      externalCase("then-chain.js"),
      externalCase("logical-fetch.js"),
      externalCase("self-invoke-fetch.js"),
      externalCase("shadowed-task.js"),
      externalCase("sequence-fetch.js"),
      externalCase("conditional-array-fetch.js"),
      externalCase("bridge-routes-fetch.js"),
      externalCase("local-helper.js"),
      externalCase("transaction-redis.js", configured),
      externalCase("computed-method.js"),
      externalCase("annotated-queue.ts"),
      externalCase("metrics-module.js", configured),
      externalCase("extra-module.ts", configured),
      externalCase("imported-factory.js", configured),
      externalCase("callback-function-call.js"),
      externalCase("helper-release-after-fetch.js"),
      externalCase("helper-release-branch-fetch.js"),
      externalCase("stored-promise-fetch.js"),
      externalCase("commonjs-redis.cjs"),
      externalCase("local-object-method-fetch.js"),
      externalCase("helper-release-param-other-client.js"),
      externalCase("bridge-call-routes-external.js"),
      externalCase("ts-two-callbacks.ts"),
      externalCase("forwarded-local-object-method.js"),
      externalCase("stored-promise-then-chain.js"),
      externalCase("stored-promise-future-write.js"),
      externalCase("local-object-call-method.js"),
      externalCase("ts-this-param-other-held.ts"),
      externalCase("stored-promise-all-and-iife.js"),
      externalCase("single-assign-stored-promise.js"),
      externalCase("switch-case-stored-promise.js"),
    ],
  };
  await expect(snapshotDocument(snapshotSuite(rule, languageOptions, suite))).toMatchFileSnapshot(
    "snapshots/postgres-no-external-call-while-holding-client.snap",
  );
});

it("exports the rule for explicit opt-in", () => {
  expect(plugin.rules[rule].meta.docs.recommended).toBe(false);
  expect(plugin.configs.recommended.rules[`no-mistakes/${rule}`]).toBeUndefined();
  expect(plugin.configs.strict.rules[`no-mistakes/${rule}`]).toBeUndefined();
});

it("validates external-call options", () => {
  const code = fixture(`${rule}/fetch-held.js`);
  expect(() => messages(code, rule, { allowModules: "ioredis" })).toThrow(/should be array/);
  expect(() => messages(code, rule, { allowReceivers: [1] })).toThrow(/should be string/);
  expect(() => messages(code, rule, { externalModules: "bullmq" })).toThrow(/should be array/);
  expect(() => messages(code, rule, { extraModules: [true] })).toThrow(/should be string/);
  expect(() => messages(code, rule, { poolFactories: "createPool" })).toThrow(/should be array/);
  expect(() => messages(code, rule, { transactionHelpers: [1] })).toThrow(/should be string/);
  expect(() => messages(code, rule, { modules: ["pg"] })).toThrow(/unexpected property/i);
});
