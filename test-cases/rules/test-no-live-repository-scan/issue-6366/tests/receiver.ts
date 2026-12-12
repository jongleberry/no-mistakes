import { readdir } from "node:fs/promises";

export const label = "notes";
export default "notes";
export function scan(root: string) {
  return readdir(root);
}
export function inspect() {
  return this.scan;
}
