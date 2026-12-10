import { readdirSync } from "node:fs";
import { dirname } from "node:path";

export function readCurrentFileParent() {
  return readdirSync(dirname(__filename));
}
