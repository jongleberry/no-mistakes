import { readdir } from "node:fs/promises";
export function zipDir(sourceDir: string) {
  return readdir(sourceDir);
}
export function zipName(name: string) {
  return name + ".zip";
}
