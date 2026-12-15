import { globSync, readdirSync } from "node:fs";
import { join } from "node:path";

function scan(pattern: string) {
  globSync(pattern);
}

export function visit(dir: string) {
  scan(join(dir, "*.txt"));
  for (const child of readdirSync(dir)) {
    if (child === "child") {
      visit(join(dir, "child"));
    }
  }
}
