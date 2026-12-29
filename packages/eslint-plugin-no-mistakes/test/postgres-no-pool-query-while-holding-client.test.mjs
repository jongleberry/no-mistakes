import tsParser from "@typescript-eslint/parser";
import { expect, it } from "vitest";
import { snapshotDocument, snapshotSuite } from "./diagnostic-snapshot.mjs";
import { fixture, messages, plugin } from "./helpers.mjs";

const rule = "postgres-no-pool-query-while-holding-client";
const languageOptions = { ecmaVersion: 2024, sourceType: "module" };
const configured = [
  {
    checkoutHelpers: ["loadHeldLines"],
    extraModules: ["@example/pg"],
    poolFactories: ["createPool"],
    transactionHelpers: ["withTransaction"],
  },
];

function poolCase(name, options) {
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

it("snapshots pool checkouts taken while a client is held", async () => {
  const suite = {
    valid: [
      poolCase("foreign-binding.js"),
      poolCase("client-query.js"),
      poolCase("other-pool.js"),
      poolCase("after-release.js"),
      poolCase("before-connect.js"),
      poolCase("imported-helper-other.js"),
      poolCase("transaction-client.js", configured),
      poolCase("suppressed.js"),
      poolCase("disabled-file.js"),
      poolCase("console-log.js"),
      poolCase("other-pool-helper.js"),
      poolCase("factory-distinct.js"),
      poolCase("release-both.js"),
      poolCase("client-destructure.js"),
      poolCase("callback-after-done.js"),
      poolCase("imported-factory.js"),
      poolCase("configured-pool.js"),
      poolCase("extra-module.ts"),
      poolCase("local-checkout-name.js", configured),
      poolCase("fetch-while-held.js"),
      poolCase("fresh-helper.js"),
      poolCase("param-helper.js"),
      poolCase("syntax-shapes.js"),
      poolCase("classify-shapes.js"),
      poolCase("import-shapes.ts"),
      poolCase("cover-calls.js"),
      poolCase("client-alias-release.js"),
      poolCase("do-while-release.js"),
      poolCase("finally-release.js"),
      poolCase("continue-join.js"),
      poolCase("conditional-release.js"),
      poolCase("deferred-field.js"),
      poolCase("other-property.js"),
      poolCase("destructured-released.js"),
      poolCase("helper-release.js"),
      poolCase("call-on-client.js"),
      poolCase("connect-other.js"),
      poolCase("checkout-other.js", [{ checkoutHelpers: ["borrow"] }]),
      poolCase("release-compare.js"),
      poolCase("while-return.js"),
      poolCase("labeled-finally.js"),
      poolCase("static-release.js"),
      poolCase("class-abort.js"),
      poolCase("transaction-default-used.js", configured),
      poolCase("factory-local-distinct.js"),
      poolCase("helper-release-before-query.js"),
      poolCase("try-catch-connect-reject.js"),
      poolCase("iife-released.js"),
      poolCase("finally-same-pool.js"),
      poolCase("helper-param-default-supplied.js"),
      poolCase("optional-alias-both.js"),
      poolCase("nested-helper-default-supplied.js"),
      poolCase("helper-release-param-query.js"),
      poolCase("held-client-dag-performance.js"),
      poolCase("forwarded-default-supplied.js"),
      poolCase("logical-nullish-fallback-client.js"),
      poolCase("try-finally-break-release.js"),
      poolCase("try-finally-catch-and-alias.js"),
      poolCase("lazy-generator-query.js"),
      poolCase("forwarded-default-wrapper-fallback.js"),
      poolCase("forwarded-default-pool-supplied.js"),
      poolCase("nested-default-supplied-x.js"),
      poolCase("try-finally-optional-client-cleanup.js"),
      poolCase("spread-conjunction-default.js"),
      poolCase("ts-this-param-default-supplied.ts"),
      poolCase("forwarded-default-function-fallback.js"),
      poolCase("captured-optional-client.js"),
      poolCase("checkout-closed.js", configured),
      poolCase("reassigned-pool.js"),
      poolCase("computed-method.js"),
      poolCase("helper-computed.js"),
      poolCase("branched-pools.js"),
      poolCase("reassigned-return.js"),
      poolCase("reassigned-effect.js"),
      poolCase("spread-prefix-helper.js"),
      poolCase("finally-return-override.js"),
      poolCase("imported-helper.js"),
      poolCase("object-member-write.js"),
      poolCase("nested-pool-selector.js"),
      poolCase("wrapped-checkout-no-arg.js", configured),
      poolCase("helper-reassigned-receiver.js"),
      poolCase("finally-replay-pool-query.js"),
      poolCase("forwarded-default-cache-fallback.js"),
      poolCase("finally-throw-pool-fallback.js"),
      poolCase("reassigned-local-pool.js"),
      poolCase("optional-opaque-provider.js"),
      poolCase("for-of-captured-optional-query.js"),
      poolCase("namespace-checkout-quiet.js", configured),
      poolCase("destructure-holder-write.js"),
      poolCase("awaited-stored-connect-release.js"),
      poolCase("helper-after-return.js"),
      poolCase("unknown-service-call.js"),
      poolCase("diamond-pool-returns.js"),
      poolCase("configured-query-helper-quiet.js", configured),
      poolCase("generator-checkout-wrapper.js"),
      poolCase("object-getter-checkout-quiet.js"),
      poolCase("switch-fallthrough-return-quiet.js"),
      poolCase("labeled-breaks-no-unlabeled-exit.js"),
      poolCase("labeled-continues-no-inner-update.js"),
      poolCase("do-while-labeled-break-abrupt.js"),
      poolCase("object-method-connect-callback-quiet.js"),
      poolCase("shadowed-pg-import.ts"),
      poolCase("transaction-callback-pool-query-clean.js", configured),
      poolCase("bare-block-pool-query-clean.js"),
      poolCase("after-exit-declarations-clean.js"),
      poolCase("pool-connect-in-if-and-try.js"),
      poolCase("pool-connect-in-if-and-try.js", configured),
    ],
    invalid: [
      poolCase("pool-binding.js"),
      poolCase("configured-pool.js", [{ poolFactories: ["createPool"] }]),
      poolCase("straight-query.js"),
      poolCase("straight-arrows.js"),
      poolCase("import-equals-pool.ts"),
      poolCase("transaction-callback-pool-query.js", configured),
      poolCase("bare-block-pool-query.js"),
      poolCase("after-exit-declarations.js"),
    ],
  };
  await expect(snapshotDocument(snapshotSuite(rule, languageOptions, suite))).toMatchFileSnapshot(
    "snapshots/postgres-no-pool-query-while-holding-client.snap",
  );
});

it("exports the rule for explicit opt-in", () => {
  expect(plugin.rules[rule].meta.docs.recommended).toBe(false);
  expect(plugin.configs.recommended.rules[`no-mistakes/${rule}`]).toBeUndefined();
  expect(plugin.configs.strict.rules[`no-mistakes/${rule}`]).toBeUndefined();
});

it("validates checkout, factory, transaction, and module options", () => {
  const code = fixture(`${rule}/held-query.js`);
  expect(() => messages(code, rule, { checkoutHelpers: "loadHeldLines" })).toThrow(
    /should be array/,
  );
  expect(() => messages(code, rule, { extraModules: [true] })).toThrow(/should be string/);
  expect(() => messages(code, rule, { poolFactories: "createPool" })).toThrow(/should be array/);
  expect(() => messages(code, rule, { transactionHelpers: [1] })).toThrow(/should be string/);
  expect(() => messages(code, rule, { modules: ["pg"] })).toThrow(/unexpected property/i);
});
