import { query } from "@example/db";
import { filtered } from "../helpers.mts";
import { ACTIVE_LOCKED, PLAIN_TAIL } from "../spread-fragments.mts";

// An initializer property can reassign what a later property reads, so the
// capture taken before the initializer runs is not the value stored: what
// the object holds is unproven either way.
export async function initializerReassignsRead() {
  let filter: unknown = ACTIVE_LOCKED;
  const options = { ignored: (filter = PLAIN_TAIL), filter };
  await query(filtered(options));  // GAP
}

// The reverse direction too: the write introduces the fragment the pre-walk
// capture cannot have seen.
export async function initializerIntroducesFragment() {
  let filter: unknown = PLAIN_TAIL;
  const options = { ignored: (filter = ACTIVE_LOCKED), filter };
  await query(filtered(options));  // GAP
}

// A write-free initializer keeps the exact capture.
export async function initializerWithoutWrites() {
  const filter = ACTIVE_LOCKED;
  const options = { ignored: 1, filter };
  await query(filtered(options));  // LOCK
}
