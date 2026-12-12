import { readdirSync } from "node:fs";
import * as os from "node:os";

export function listScratch() {
  const scratch = os.tmpdir();
  return readdirSync(scratch);
}
