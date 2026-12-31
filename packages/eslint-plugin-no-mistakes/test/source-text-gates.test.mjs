import { expect, it } from "vitest";
import { plugin, require } from "./helpers.mjs";

const {
  mayContainAnyName,
  mayContainName,
  mayContainTestRegistration,
} = require("../src/helpers.js");

function context(text, filename = "src/example.test.ts", options = {}) {
  return { filename, options: [options], sourceCode: { text } };
}

function create(rule, text, filename, options) {
  return plugin.rules[rule].create(context(text, filename, options));
}

it("treats backslashes as possible hidden text", () => {
  expect(mayContainName(context("const value = 1;"), "fetch")).toBe(false);
  expect(mayContainName(context(String.raw`const digit = /\d/;`), "fetch")).toBe(true);
  expect(mayContainName(context(String.raw`globalThis["f\etch"]`), "fetch")).toBe(true);
  expect(mayContainName(context(String.raw`globalThis["fe\x74ch"]`), "fetch")).toBe(true);
  expect(mayContainName(context(String.raw`process.ar\u0067v`), "argv")).toBe(true);
  expect(mayContainName(context(String.raw`import ".\146ke"`), "fake")).toBe(true);
  expect(mayContainName(context("f\\" + "\n" + "etch"), "fetch")).toBe(true);
});

it("keeps analysis when the host omits source text", () => {
  const host = { filename: "src/example.test.ts", options: [{}], sourceCode: {} };
  expect(mayContainName(host, "fetch")).toBe(true);
  expect(mayContainAnyName(host, ["fetch"])).toBe(true);
  expect(mayContainTestRegistration(host)).toBe(true);
  expect(mayContainTestRegistration(context("const value = 1;"))).toBe(false);
  expect(mayContainTestRegistration(context(String.raw`const digit = /\d/;`))).toBe(true);
});

it("skips visitor registration when rule-specific evidence cannot occur", () => {
  const irrelevant = [
    [
      "postgres-no-external-call-while-holding-client",
      "async function run(pool) { const client = await pool.connect(); await work(); }",
    ],
    ["nextjs-no-manual-script-tags", "const view = <div />;"],
    ["test-no-error-message-matching", "expect(value).toBe(1);"],
    ["test-no-shared-state", "const value = compute();"],
    ["no-import-only-test-files", 'import "./helper";'],
  ];
  for (const [rule, text] of irrelevant) expect(create(rule, text)).toEqual({});
});

it("keeps postgres analysis for open-ended transaction factory exports", () => {
  for (const exportName of ["default", "*"]) {
    const visitors = create(
      "postgres-no-external-call-while-holding-client",
      "async function run() { await fetch('/'); }",
      undefined,
      {
        transactionFactories: [{ module: "./db", export: exportName }],
      },
    );
    expect(Object.keys(visitors).length).toBeGreaterThan(0);
  }
});

it("registers visitors when rule-specific evidence can occur", () => {
  const relevant = [
    [
      "postgres-no-external-call-while-holding-client",
      'async function run(pool) { const client = await pool.connect(); await fetch("/"); }',
    ],
    ["nextjs-no-manual-script-tags", 'const view = < script src="/x.js" />;'],
    ["test-no-error-message-matching", 'expect(error.message).toBe("x");'],
    ["test-no-shared-state", 'it("runs", () => {});'],
    ["test-no-shared-state", 'import { x } from "vitest"; x("runs", () => {});'],
    ["no-import-only-test-files", 'import "./other.test";'],
  ];
  for (const [rule, text] of relevant) {
    expect(Object.keys(create(rule, text)).length).toBeGreaterThan(0);
  }
});
