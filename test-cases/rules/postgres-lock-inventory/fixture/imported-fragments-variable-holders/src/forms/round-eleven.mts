import { query } from "@example/db";
import { filtered } from "../helpers.mts";
import { ACTIVE_LOCKED } from "../spread-fragments.mts";

declare const on: boolean;

// An arithmetic compound produces a primitive whatever the operands held,
// so the fragment is certainly gone: the query provably takes no lock.
export async function arithmeticCompoundClears() {
  let filter: unknown = ACTIVE_LOCKED;
  filter *= ACTIVE_LOCKED;
  await query(filtered({ filter }));
}

// In a branch the compound may never run, so the fragment may survive and
// what filter holds is unproven.
export async function arithmeticCompoundInBranch() {
  let filter: unknown = ACTIVE_LOCKED;
  if (on) {
    filter *= 2;
  }
  await query(filtered({ filter }));  // GAP
}

// A logical compound may keep the old value, so what filter holds is
// unproven even when the right side is plain.
export async function logicalCompoundKeeps() {
  let filter: unknown = ACTIVE_LOCKED;
  filter ||= null;
  await query(filtered({ filter }));  // GAP
}
