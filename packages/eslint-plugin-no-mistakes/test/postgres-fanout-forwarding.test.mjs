import tsParser from "@typescript-eslint/parser";
import { expect, it } from "vitest";
import { snapshotDocument, snapshotSuite } from "./diagnostic-snapshot.mjs";
import { fixture } from "./helpers.mjs";

const languageOptions = {
  ecmaVersion: 2024,
  sourceType: "module",
  globals: {},
  parserOptions: { ecmaFeatures: { jsx: true } },
};

function fanoutCase(name, executorNames) {
  return {
    code: fixture(`postgres-executor-recall/${name}.ts`),
    filename: "fixture.ts",
    options: [{ importSpecifier: "@example/db", ...(executorNames && { executorNames }) }],
    languageOptions: { parser: tsParser },
  };
}

const suite = {
  valid: [
    // checks call/apply on Promise.all and map with the actual collection receiver.
    // Zero findings.
    fanoutCase("fanout-forwarding", []),
    // preserves line, next-line, and file suppression.
    // Zero findings.
    fanoutCase("fanout-forwarding-suppressed"),
    fanoutCase("fanout-forwarding-file"),
    // leaves bounded receivers and unknown forwarding arguments alone.
    // Zero findings.
    fanoutCase("fanout-forwarding-silent"),
  ],
  invalid: [
    // checks call/apply on Promise.all and map with the actual collection receiver.
    // 15 unboundedFanout findings.
    fanoutCase("fanout-forwarding"),
  ],
};

it("snapshots postgres-no-unbounded-query-fanout diagnostics", async () => {
  await expect(
    snapshotDocument(snapshotSuite("postgres-no-unbounded-query-fanout", languageOptions, suite)),
  ).toMatchFileSnapshot("snapshots/postgres-fanout-forwarding.snap");
}, 30_000);

it("reports configured queries passed to a local per-item callback parameter", async () => {
  const actual = snapshotSuite("postgres-no-unbounded-query-fanout", languageOptions, {
    valid: [],
    invalid: [fanoutCase("fanout-callback-parameter")],
  });
  expect(actual[0].findings.map(({ line, messageId }) => ({ line, messageId }))).toEqual([
    { line: 9, messageId: "unboundedFanout" },
    { line: 16, messageId: "unboundedFanout" },
    { line: 28, messageId: "unanalyzableHelperCall" },
    { line: 32, messageId: "unanalyzable" },
    { line: 33, messageId: "unanalyzable" },
    { line: 40, messageId: "unboundedFanout" },
    { line: 49, messageId: "unboundedFanout" },
    { line: 62, messageId: "unboundedFanout" },
    { line: 70, messageId: "unboundedFanout" },
    { line: 77, messageId: "unboundedFanout" },
    { line: 85, messageId: "unboundedFanout" },
    { line: 88, messageId: "unboundedFanout" },
    { line: 90, messageId: "unboundedFanout" },
    { line: 92, messageId: "unboundedFanout" },
    { line: 98, messageId: "unanalyzableHelperCall" },
    { line: 103, messageId: "unboundedFanout" },
    { line: 104, messageId: "unboundedFanout" },
  ]);
  await expect(snapshotDocument(actual)).toMatchFileSnapshot(
    "snapshots/postgres-fanout-callback-parameter.snap",
  );
});

it("reports a transaction wrapper of another file once it is configured", () => {
  const item = fanoutCase("fanout-callback-parameter");
  const lines = (option) =>
    snapshotSuite("postgres-no-unbounded-query-fanout", languageOptions, {
      invalid: [{ ...item, options: [{ ...item.options[0], ...option }] }],
    })[0]
      .findings.filter(({ messageId }) => messageId === "unboundedFanout")
      .map(({ line }) => line);
  // Line 105 is `withTx(async () => write(...))`. Without the option, `withTx` can be a limiter.
  expect(lines({})).not.toContain(105);
  expect(lines({ transactionCallbackNames: ["withTx"] })).toEqual([...lines({}), 105]);
});
