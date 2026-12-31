import { readFileSync } from "node:fs";
import { expect, it } from "vitest";
import { fixture, lint, plugin, require } from "./helpers.mjs";

const code = readFileSync(
  new URL("../../../test-cases/eslint-plugin/file-scope/cart.js", import.meta.url),
  "utf8",
);
const scope = { checkedPathPatterns: ["src/**/*.js"], allowedPathPatterns: ["src/net/**"] };
const fetchRule = "no-mistakes/no-global-fetch-outside-helper";
const importRule = "no-mistakes/no-banned-import-outside-allowed-paths";
const mockRule = "no-mistakes/vitest-mock-test-file-naming";
const rules = {
  [mockRule]: "error",
  [fetchRule]: ["error", scope],
  [importRule]: [
    "error",
    { ...scope, bannedImports: [{ module: "node:http", names: ["request"] }] },
  ],
};

it("applies test naming independently of checked and allowed paths", () => {
  const findings = (file) => lint(code, rules, file).map((message) => message.ruleId);
  expect(findings("src/cart.spec.js")).toEqual([mockRule, fetchRule, importRule]);
  expect(findings("src/net/cart.test.js")).toEqual([mockRule]);
  expect(findings("src/cart.mock.test.js")).toEqual([fetchRule, importRule]);
  expect(findings("lib/cart.js")).toEqual([]);
});

const nameRules = {
  [fetchRule]: ["error", scope],
  "no-mistakes/no-argv-main-guard": "error",
  "no-mistakes/no-vitest-sequential": "error",
};

it("skips visitor registration when required names cannot occur", () => {
  const text = fixture("postgres-scoped/relative-inside/orders.ts");
  for (const id of Object.keys(nameRules)) {
    const rule = plugin.rules[id.slice("no-mistakes/".length)];
    expect(
      rule.create({ filename: "src/cart.test.js", sourceCode: { text }, options: [scope] }),
    ).toEqual({});
  }
});

it("checks escaped property names in all three rules", () => {
  const text = readFileSync(new URL("fixtures/escaped-names.mjs.txt", import.meta.url), "utf8");
  expect(lint(text, nameRules, "src/cart.test.js").map((message) => message.ruleId)).toEqual(
    Object.keys(nameRules),
  );
});

const { mayContainAnyName, mayContainName } = require("../src/helpers.js");

function gateContext(text, filename = "src/example.test.ts", options = {}) {
  return { filename, options: [options], sourceCode: { text } };
}

function createGatedRule(rule, text, filename, options) {
  return plugin.rules[rule].create(gateContext(text, filename, options));
}

it("treats backslashes as possible hidden text", () => {
  expect(mayContainName(gateContext("const value = 1;"), "fetch")).toBe(false);
  expect(mayContainName(gateContext(String.raw`const digit = /\d/;`), "fetch")).toBe(true);
  expect(mayContainName(gateContext(String.raw`globalThis["f\etch"]`), "fetch")).toBe(true);
  expect(mayContainName(gateContext(String.raw`globalThis["fe\x74ch"]`), "fetch")).toBe(true);
  expect(mayContainName(gateContext(String.raw`process.ar\u0067v`), "argv")).toBe(true);
  expect(mayContainName(gateContext(String.raw`import ".\146ke"`), "fake")).toBe(true);
  expect(mayContainName(gateContext("f\\" + "\n" + "etch"), "fetch")).toBe(true);
});

it("keeps analysis when the host omits source text", () => {
  const host = { filename: "src/example.test.ts", options: [{}], sourceCode: {} };
  expect(mayContainName(host, "fetch")).toBe(true);
  expect(mayContainAnyName(host, ["fetch"])).toBe(true);
});

it("skips visitor registration when rule-specific evidence cannot occur", () => {
  const irrelevant = [
    [
      "postgres-no-external-call-while-holding-client",
      "async function run(pool) { const client = await pool.connect(); await work(); }",
    ],
    ["nextjs-no-manual-script-tags", "const view = <div />;"],
    ["test-no-error-message-matching", "expect(value).toBe(1);"],
    ["no-import-only-test-files", 'import "./helper";'],
  ];
  for (const [rule, text] of irrelevant) expect(createGatedRule(rule, text)).toEqual({});
});

it("keeps postgres analysis for open-ended transaction factory exports", () => {
  for (const exportName of ["default", "*"]) {
    const visitors = createGatedRule(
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
    ["no-import-only-test-files", 'import "./other.test";'],
  ];
  for (const [rule, text] of relevant) {
    expect(Object.keys(createGatedRule(rule, text)).length).toBeGreaterThan(0);
  }
});
