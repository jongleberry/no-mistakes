import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "vitest";

const loaders = {
  order: () => readFileSync("data/unknown-call.json", "utf8"),
};

test("loads the configured fixture", () => {
  const name = (process.env.FIXTURE ?? "order") as keyof typeof loaders;
  assert.ok(loaders[name]());
});
