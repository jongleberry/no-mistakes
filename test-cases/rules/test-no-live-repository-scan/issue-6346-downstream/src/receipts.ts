import { readdirSync } from "node:fs";

export function listReceipts() {
  const directory = process.env.SYNTHETIC_RECEIPTS!;
  return readdirSync(directory);
}
