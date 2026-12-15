import { readdirSync } from "node:fs";

export function scanCjs(root: string) {
  return readdirSync(root);
}
