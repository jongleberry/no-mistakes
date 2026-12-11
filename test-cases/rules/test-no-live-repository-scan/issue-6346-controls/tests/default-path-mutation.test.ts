import { readdirSync } from "node:fs";
import path from "node:path";
import alias from "path";
import { test } from "vitest";

test("a mutation through a second default import invalidates the path proof", () => {
  alias.join = (..._components: string[]) => "src";
  readdirSync(path.join("assets", "migrations"));
});
