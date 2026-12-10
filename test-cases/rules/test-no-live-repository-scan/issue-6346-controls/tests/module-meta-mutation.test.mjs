import { readdirSync } from "node:fs";
import path from "node:path";
import { test } from "vitest";

test("a reassigned module filename does not prove asset containment", () => {
  import.meta.filename = path.resolve("tests/nested/entry.mjs");
  readdirSync(path.join(path.dirname(import.meta.filename), "../assets/migrations"));
});
