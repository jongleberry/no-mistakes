import { readdirSync } from "node:fs";
import path from "node:path";
import { test } from "vitest";

test("normalize ignores arguments after the path", () => {
  readdirSync(path.normalize("src", "../assets/migrations"));
});

test("a local normalize wrapper can use more than one argument", () => {
  const normalize = (base, tail) => path.join(base, tail);
  readdirSync(normalize("fixtures", "../src"));
});
