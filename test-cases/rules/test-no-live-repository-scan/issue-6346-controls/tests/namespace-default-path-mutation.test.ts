import { readdirSync } from "node:fs";
import path from "node:path";
import * as alias from "path";
import { test } from "vitest";

test("a namespace's default member can replace the Node path helper", () => {
  alias.default.join = (..._components: string[]) => "src";
  readdirSync(path.join("assets", "migrations"));
});
