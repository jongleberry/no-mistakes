import { query } from "@example/db";
import { filtered } from "../helpers.mts";
import { ACTIVE_LOCKED, PLAIN_TAIL } from "../spread-fragments.mts";

declare const on: boolean;

// A write inside the destructuring initializer's own evaluation reorders
// what its properties read exactly as a write in the pattern does, so the
// capture is unproven in both directions.
export async function destructuringInitWrites() {
  let filter: unknown = ACTIVE_LOCKED;
  const { filter: copy } = { ignored: (filter = PLAIN_TAIL), filter };
  await query(filtered({ filter: copy })); // GAP
}

// The write-free initializer twin keeps its exact lock.
export async function destructuringInitPure() {
  let filter: unknown = ACTIVE_LOCKED;
  const { filter: copy } = { ignored: 1, filter };
  await query(filtered({ filter: copy })); // LOCK
}

// A var destructuring initializer under uncertain control flow may never
// run, so what the binding holds after is the merge of both paths, not the
// install.
export async function conditionalVarDestructuring() {
  var filter: unknown = PLAIN_TAIL;
  if (on) var { filter } = { filter: ACTIVE_LOCKED };
  await query(filtered({ filter })); // GAP
}

// Straight-line, the same declaration installs exactly as it always does:
// the fragment is the value the use provably sees.
export async function unconditionalVarDestructuring() {
  var filter: unknown = PLAIN_TAIL;
  var { filter } = { filter: ACTIVE_LOCKED };
  await query(filtered({ filter })); // LOCK
}

// A loop target writing a captured object's property rebinds it once per
// iteration exactly as a member assignment does, so the capture inside the
// nested function cannot know what it holds.
export async function loopMemberTargetMutates() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // GAP
  }
  for (options.filter of [PLAIN_TAIL]) { break; }
  await run();
}

// A loop target writing no member of the object leaves the capture exact,
// so the use still reads its exact lock.
export async function loopMemberTargetPure() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // LOCK
  }
  let other = { filter: PLAIN_TAIL };
  for (other.filter of [PLAIN_TAIL]) { break; }
  await run();
}
