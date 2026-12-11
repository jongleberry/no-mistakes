import { readdirSync } from "node:fs";
import { dirname, resolve } from "node:path";

export function readReassignedFileParent() {
  __filename = resolve("src", "scan.cts");
  return readdirSync(dirname(__filename));
}
