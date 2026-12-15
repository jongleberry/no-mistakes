import { readdirSync } from "node:fs";

export function scanEsm(root: string) {
  return readdirSync(root);
}
