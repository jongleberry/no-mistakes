import { readdirSync } from "node:fs";

export const extension = ".bundle";

export function bundleEntries(folder: string) {
  return readdirSync(folder);
}
