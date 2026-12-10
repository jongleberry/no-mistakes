import { readdirSync } from "node:fs";
import path from "node:path";
import { test } from "vitest";

test("normalize ignores arguments after the path", () => {
  readdirSync(path.normalize("src", "../assets/migrations"));
});
