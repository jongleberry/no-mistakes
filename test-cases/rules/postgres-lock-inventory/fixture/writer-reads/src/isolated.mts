import { query } from "@example/db";
import { whole, importedLock } from "./helpers.mts";

// No call in this file takes a member expression as an argument.
export async function isolated() {
  const options = { lock: 1 };
  options.lock = importedLock;
  await query(whole(options)); // GAP
}
