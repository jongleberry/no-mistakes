import { test } from "vitest";
import { readdir } from "node:fs/promises";
import { resolve } from "node:path";
test("lists shipped migrations", () => {
  return readdir(resolve("assets/migrations"));
});
