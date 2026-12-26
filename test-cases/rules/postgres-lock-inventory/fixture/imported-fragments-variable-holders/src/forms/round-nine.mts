import { query } from "@example/db";
import { filtered } from "../helpers.mts";
import { ACTIVE_LOCKED, PLAIN_TAIL } from "../spread-fragments.mts";
declare const on: boolean;

// A conditional initializer that selects a holder shares its object exactly
// as a direct copy does, so poisoning the source must reach the copy.
export async function conditionalSelectsHolder() {
  const source = { filter: ACTIVE_LOCKED };
  const options = on ? source : source;
  source.filter = PLAIN_TAIL;
  await query(filtered(options));  // GAP
}

// The write-free twin keeps the exact lock.
export async function conditionalSelectsUnmutated() {
  const source = { filter: ACTIVE_LOCKED };
  const options = on ? source : source;
  await query(filtered(options));  // LOCK
}
