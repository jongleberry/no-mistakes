import { readdirSync } from "node:fs";
import path from "node:path";
import { test } from "vitest";

test("a dynamic import can expose the same Node path object", async () => {
  const alias = await import("node:path");
  alias.default.join = (..._components: string[]) => "src";
  readdirSync(path.join("assets", "migrations"));
});
