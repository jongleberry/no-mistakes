import { query } from "@example/db";
import { anyOf as options, filtered } from "../helpers.mts";
import { ACTIVE_LOCKED, PLAIN_TAIL } from "../spread-fragments.mts";

// A local holder shadowing the imported name is no import at all: the copy
// shares its object exactly as any local copy does, so the member write
// reaching the pair leaves what the query reads unanalyzable.
export async function shadowedCopyMutation() {
  const options = { filter: ACTIVE_LOCKED };
  const copy = options;
  options.filter = PLAIN_TAIL;
  await query(filtered(copy)); // GAP
}

// The unrelated-write twin keeps the exact lock: a mutation reaching only
// another object leaves the copied one exactly as it was recorded.
export async function shadowedCopyUnrelatedExact() {
  const options = { filter: ACTIVE_LOCKED };
  const unrelated = { filter: PLAIN_TAIL };
  const copy = options;
  unrelated.filter = PLAIN_TAIL;
  await query(filtered(copy)); // LOCK
}
