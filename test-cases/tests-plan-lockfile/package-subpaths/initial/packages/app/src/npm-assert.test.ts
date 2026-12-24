import assert from "assert/build/assert.js";
import { test } from "vitest";

test("npm assert", () => {
  assert.equal(1 + 1, 2);
});
