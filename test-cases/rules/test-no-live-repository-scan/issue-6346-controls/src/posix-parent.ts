import { readdir } from "node:fs/promises";
import { dirname } from "node:path/posix";

export function listViaPosixParent(file: string) {
  return readdir(dirname(file));
}
