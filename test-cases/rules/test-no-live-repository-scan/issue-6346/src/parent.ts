import { readdir } from "node:fs/promises";
import { dirname } from "node:path";
export function listParent(file: string) {
  return readdir(dirname(file));
}
