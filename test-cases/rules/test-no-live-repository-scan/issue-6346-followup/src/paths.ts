import { readdirSync } from "node:fs";
import { dirname, basename } from "node:path";
export function readSiblingEntries(file: string) {
  return readdirSync(dirname(file));
}
export function shortName(file: string) {
  return basename(file);
}
