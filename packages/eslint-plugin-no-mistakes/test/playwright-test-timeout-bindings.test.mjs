import assert from "node:assert/strict";
import tsParser from "@typescript-eslint/parser";
import { it } from "vitest";
import { fixture, require } from "./helpers.mjs";

const { createBindings } = require("../src/rules/playwright-test-timeout-bindings");

it("indexes callback arguments once and keeps registration lookup per file", () => {
  const ast = tsParser.parse(fixture("playwright-test-timeout-cap/effective-registration.ts"));
  const calls = ast.body.slice(1).map((statement) => statement.expression);
  const first = calls[0].arguments.at(-1);
  const second = calls[1].arguments.at(-1);
  const context = { sourceCode: { getScope: () => null } };
  const names = new Set(["test"]);
  const bindings = createBindings(context, new Set(), {}, calls, names);
  assert.deepEqual(bindings.registrationFor(first), [calls[0]]);
  Object.defineProperty(calls[0], "arguments", {
    get() {
      throw new Error("Revisited an unrelated call");
    },
  });
  assert.deepEqual(bindings.registrationFor(second), [calls[1]]);
  assert.deepEqual(createBindings(context, new Set(), {}, [], names).registrationFor(first), []);
});
