import { test } from "vitest";
import { readdir } from "node:fs/promises";
import { resolve } from "node:path";
test("lists a live sibling", () => {
  return readdir(resolve("assets/migrations-source"));
});
