import { readdirSync } from "node:fs";
import { join } from "node:path";

export function visit(dir: string) {
  for (const child of readdirSync(dir)) {
    if (child === "child") {
      visit(join(dir, "child"));
    }
  }
}
