import { readdir } from "node:fs/promises";
import { basename, dirname } from "node:path";
export function inspectFile(file: string) {
  return readdir(dirname(file));
}
export function formatFile(file: string) {
  return basename(file);
}
