import { readdirSync } from "node:fs";
import path from "node:path";
import { default as alias } from "path";
import { test } from "vitest";

test("a named default import can replace the Node path helper", () => {
  alias.join = (..._components: string[]) => "src";
  readdirSync(path.join("assets", "migrations"));
});
