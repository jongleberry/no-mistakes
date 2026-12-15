import { readdirSync } from "node:fs";

export function scanImpl(root: string) {
  return readdirSync(root);
}
