import { readFileSync } from "node:fs";
import { expect, it } from "vitest";
import { fixture, lint, plugin } from "./helpers.mjs";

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
