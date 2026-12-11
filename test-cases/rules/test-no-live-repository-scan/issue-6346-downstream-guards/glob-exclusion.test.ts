import { globSync as fastGlobSync } from "fast-glob";
import { globSync } from "glob";
import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

function scan(pattern: string) {
  const root = mkdtempSync(join(tmpdir(), "exclusion-"));
  return fastGlobSync([join(root, pattern), "!src/*.ts"]);
}

scan("*.ts");
fastGlobSync(["!src/*.ts"]);
fastGlobSync(["!(src)/*.ts"]);
globSync(["!src/*.ts"]);

fastGlobSync(["!ignored.ts"]);
fastGlobSync(["!ignored.ts"], { baseNameMatch: true });
fastGlobSync(["!{(src),local}/*.ts"]);
