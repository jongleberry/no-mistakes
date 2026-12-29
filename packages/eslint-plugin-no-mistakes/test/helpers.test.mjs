import { readFileSync } from "node:fs";
import { expect, it } from "vitest";
import { lint } from "./helpers.mjs";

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
