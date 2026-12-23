import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { it } from "vitest";
import { register } from "./registry";

it("named function", function readsFixture() {
  assert.ok(readFileSync("data/named-function.json", "utf8"));
});

register({
  load: () => readFileSync("data/object-argument.json", "utf8"),
});
