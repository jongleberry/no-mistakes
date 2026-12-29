import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { it } from "vitest";
import { getLinter, plugin } from "./helpers.mjs";

const text = readFileSync(new URL("./fixtures/lint-rule-cost.ts.txt", import.meta.url), "utf8");
const react = plugin.rules["react-no-nullish-react-node"];

it("skips React listeners only when source text rules out coalescing", () => {
  assert.deepEqual(react.create({ sourceCode: { text } }), {});
  for (const sourceCode of [{}, { text: "value ?? fallback" }]) {
    assert.equal(typeof react.create({ sourceCode }).LogicalExpression, "function");
  }
});

it("follows an outer fetch alias and respects shadowed roots and fetch parameters", () => {
  const messages = getLinter().verify(text, {
    plugins: { "no-mistakes": plugin },
    rules: plugin.configs.recommended.rules,
  });
  assert.deepEqual(
    messages.map(({ ruleId, line, column }) => [ruleId, line, column]),
    [
      ["no-mistakes/nextjs-static-fetch-url", 3, 11],
      ["no-mistakes/nextjs-static-fetch-method", 3, 18],
    ],
  );
});

it("continues past a map miss and searches variables in an array-only parent", () => {
  const scope = {
    set: new Map(),
    get variables() {
      throw new Error("A scope with a map should never scan its variables");
    },
    upper: { variables: [{ name: "window", defs: [{ type: "Parameter" }] }] },
  };
  const listener = plugin.rules["nextjs-static-fetch-url"].create({
    sourceCode: { getScope: () => scope },
    report: () => assert.fail("window is shadowed"),
  });
  listener.CallExpression({
    type: "CallExpression",
    callee: {
      type: "MemberExpression",
      object: { type: "Identifier", name: "window" },
      property: { type: "Identifier", name: "fetch" },
      computed: false,
    },
    arguments: [],
  });
});
