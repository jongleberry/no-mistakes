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

import * as path from "node:path";
const byPath = (pattern: string) => globSync(pattern);
const byProperty = ({ pattern }: { pattern: string }) => globSync(pattern);
const byAlias = (pattern: string) => globSync(pattern);
const byInput = (pattern: string) => globSync(pattern);
const byUnsafeProperty = ({ pattern }: { pattern: string }) => globSync(pattern);
const byUnsafeAlias = (pattern: string) => globSync(pattern);
const unsafeChild = "{../src,ok}";
const more = (base: string, child: string) => {
  byPath(path.resolve(base, "*.json"));
  byProperty({ pattern: join(base, "*.json") });
  const pattern = join(base, "*.json");
  byAlias(pattern);
  byInput(join(base, child, "*.json"));
  byUnsafeProperty({ pattern: join(base, unsafeChild) });
  const escape = join(base, unsafeChild);
  byUnsafeAlias(escape);
};
more(root, process.argv[2]);

const spread = ({ pattern }: { pattern: string }) => globSync(pattern);
const replaced = ({ pattern }: { pattern: string }) => globSync(pattern);
const options = (base: string) => {
  const defaults = { pattern: join(base, unsafeChild) };
  spread({ ...defaults, pattern: join(base, "*.json") });
  replaced({ pattern: join(base, "*.json"), ...defaults });
};
options(root);
