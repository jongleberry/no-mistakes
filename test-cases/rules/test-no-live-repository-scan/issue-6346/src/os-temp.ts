import { readdir } from "node:fs/promises";
import os from "node:os";
export function listTemp() {
  return readdir(os.tmpdir());
}
