import { readdirSync } from "node:fs";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { test } from "vitest";

test("a reassigned module URL does not prove asset containment", () => {
  import.meta["url"] = pathToFileURL(path.resolve("tests/nested/entry.mjs")).href;
  readdirSync(path.join(path.dirname(fileURLToPath(import.meta.url)), "../assets/migrations"));
  readdirSync(new URL("../assets/migrations", import.meta.url));
});
