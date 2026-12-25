import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { globSync } from "tinyglobby";
import { test } from "vitest";

test("reads the configured order", () => {
  assert.ok(readFileSync(process.env.ORDER_FILE!, "utf8"));
});

test("reads a pattern the glob parser rejects", () => {
  assert.ok(globSync("data/[draft*.json"));
});
