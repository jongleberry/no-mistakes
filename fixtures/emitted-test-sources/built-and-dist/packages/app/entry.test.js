import { compute } from "@synth/base-ext/dist/entry.js";
import { label } from "@synth/base-ext/dist/mod.mjs";
import { test } from "node:test";
import { strictEqual } from "node:assert";
test("compute", () => {
  strictEqual(compute(2), 6);
  strictEqual(label, "module");
});
