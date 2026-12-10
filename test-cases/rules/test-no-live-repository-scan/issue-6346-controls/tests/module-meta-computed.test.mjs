import { readdirSync } from "node:fs";
import path from "node:path";
import { test } from "vitest";

test("a computed metadata write does not prove asset containment", () => {
  const key = "filename";
  import.meta[key] = path.resolve("tests/nested/entry.mjs");
  readdirSync(path.join(path.dirname(import.meta.filename), "../assets/migrations"));
});
