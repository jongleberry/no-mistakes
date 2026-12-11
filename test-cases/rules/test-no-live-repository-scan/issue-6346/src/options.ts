import { readdir } from "node:fs/promises";
export function listLocal(options: { localDir: string }) {
  return readdir(options.localDir);
}
export default function displayName(name: string) {
  return name.toUpperCase();
}
