import { readdirSync } from "node:fs";
import path from "node:path";
import { test } from "vitest";

test("an aliased module metadata object does not prove asset containment", () => {
  const metadata = import.meta;
  metadata.filename = path.resolve("tests/nested/entry.mjs");
  readdirSync(path.join(path.dirname(import.meta.filename), "../assets/migrations"));
});
