import assert from "node:assert/strict";
import fs from "node:fs";
import { resolve } from "node:path";
import tsParser from "@typescript-eslint/parser";
import { it, vi } from "vitest";
import { __dirname, fixture, require } from "./helpers.mjs";

const { callDisposition, executorOptionDefaults } = require("../src/rules/postgres-executor");
const { collectScopedExecutors } = require("../src/rules/postgres-scoped-executors");

it("resolves a non-executor call only once", () => {
  const resolveCall = vi.fn(() => null);
  assert.equal(callDisposition({ type: "CallExpression" }, { resolveCall }), null);
  assert.equal(resolveCall.mock.calls.length, 1);
});

it("checks imported names before looking up a relative import's package", () => {
  const name = "postgres-scoped/relative-inside/orders.ts";
  const filename = resolve(__dirname, "../../../test-cases/eslint-snippets/fixture", name);
  const ast = tsParser.parse(fixture(name), { range: true });
  const options = executorOptionDefaults({ importSpecifier: "@example/db" });
  const read = vi.spyOn(fs, "readFileSync");
  try {
    assert.deepEqual(collectScopedExecutors(ast, options, filename), []);
    assert.equal(read.mock.calls.length, 0);
    const configured = { ...options, executorFactoryNames: ["openTransaction"] };
    assert.deepEqual(
      collectScopedExecutors(ast, configured, filename).map((entry) => entry.name),
      ["tx"],
    );
    assert.equal(read.mock.calls[0][0], resolve(filename, "../package.json"));
  } finally {
    read.mockRestore();
  }
});
