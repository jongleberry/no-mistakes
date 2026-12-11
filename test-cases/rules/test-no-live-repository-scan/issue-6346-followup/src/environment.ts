import { readdirSync } from "node:fs";
export function listReceipts() {
  return readdirSync(process.env.SYNTHETIC_RECEIPTS!);
}
