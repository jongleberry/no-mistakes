import { globSync } from "node:fs";
import { join } from "node:path";
export function defaults(pattern = join(import.meta.dirname, "fixtures/*.json")) {
  globSync(pattern);
}
export function nested({ pattern = join(import.meta.dirname, "fixtures/*.json") }) {
  globSync(pattern);
}
