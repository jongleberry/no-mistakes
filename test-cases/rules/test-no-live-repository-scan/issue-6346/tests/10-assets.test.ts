import { test } from "vitest";
import { readdir } from "node:fs/promises";
import path from "node:path";
test("lists shipped migrations", () => {
  return readdir(path.resolve(import.meta.dirname, "../assets/migrations")).then((files) =>
    files.filter((file) => path.extname(file) === ".sql"),
  );
});
