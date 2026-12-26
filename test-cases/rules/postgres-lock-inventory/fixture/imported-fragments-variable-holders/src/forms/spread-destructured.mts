import { query } from "@example/db";
import { filtered } from "../helpers.mts";
import { ACTIVE_LOCKED, PLAIN_TAIL } from "../spread-fragments.mts";

declare const overrides: { filter?: unknown };

// A spread after the property may overwrite it, so the destructured read is
// not the earlier fragment's certainty; the plain twin stays clean.
export async function spreadDestructured() {
  const options = { filter: ACTIVE_LOCKED, ...overrides };
  const { filter } = options;
  await query(filtered({ filter })); // GAP
  const plain = { filter: PLAIN_TAIL };
  const { filter: plainFilter } = plain;
  await query(filtered({ filter: plainFilter }));
}
