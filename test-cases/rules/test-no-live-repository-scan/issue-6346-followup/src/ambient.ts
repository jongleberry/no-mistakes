import { readdirSync } from "node:fs";
import * as os from "node:os";
export function listCurrentScratch() {
  return readdirSync(os.tmpdir());
}
