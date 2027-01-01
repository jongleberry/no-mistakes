import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { it } from "vitest";
import { plugin } from "./helpers.mjs";

const text = readFileSync(new URL("./fixtures/lint-rule-cost.ts.txt", import.meta.url), "utf8");
const react = plugin.rules["react-no-nullish-react-node"];

it("skips React listeners only when source text rules out coalescing", () => {
  assert.deepEqual(react.create({ sourceCode: { text } }), {});
  for (const sourceCode of [{}, { text: "value ?? fallback" }]) {
    assert.equal(typeof react.create({ sourceCode }).LogicalExpression, "function");
  }
});
