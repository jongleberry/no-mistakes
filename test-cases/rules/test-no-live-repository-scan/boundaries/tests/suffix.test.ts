import { globSync, mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const root = mkdtempSync(join(tmpdir(), "sample-"));
const name = "data";
const resolved = (pattern: string) => globSync(pattern);
const named = (pattern: string) => globSync(pattern);
const asserted = (pattern: string) => globSync(pattern);
const literalChild = (pattern: string) => globSync(pattern);
const forward = (base: string) => {
  resolved(resolve(base, "*.json"));
  named(join(base, name));
  asserted(join(base!, "*.json"));
  literalChild(join(base, "data", "*.json"));
};
forward(root);
