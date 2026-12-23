import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "vitest";

function loadLegacyOrder() {
  return readFileSync("data/uncalled.json", "utf8");
}

() => readFileSync("data/uncalled.json", "utf8");

test("counts loaders without running them", () => {
  const loaders = [() => readFileSync("data/uncalled.json", "utf8")];
  assert.equal(loaders.length, 1);
});
