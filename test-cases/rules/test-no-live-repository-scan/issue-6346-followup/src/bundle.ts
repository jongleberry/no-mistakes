import { readdirSync } from "node:fs";
export function bundleEntries(folder: string) {
  return readdirSync(folder);
}
export function bundleLabel(label: string) {
  return label + ".bundle";
}
