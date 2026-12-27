import { query } from "@example/db";
import { filtered } from "../helpers.mts";
import { ACTIVE_LOCKED, PLAIN_TAIL } from "../spread-fragments.mts";

// A fragment copied into a variable is fragment-shaped inside a stored
// object exactly as the import itself is.
export async function copiedIntoObject() {
  const filter = ACTIVE_LOCKED;
  const options = { filter };
  await query(filtered(options));  // LOCK
  const plain = PLAIN_TAIL;
  const plainOptions = { filter: plain };
  await query(filtered(plainOptions));
}
