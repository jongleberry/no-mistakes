import { query } from "@example/db";
import { filtered } from "../helpers.mts";
import { ACTIVE_LOCKED, PLAIN_TAIL } from "../spread-fragments.mts";

// Storing into a member target of a destructuring assignment shares the
// receiver exactly as a direct member assignment does: what the position
// supplies, a write through the receiver reaches.
export async function memberTargetMutates() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // GAP
  }
  const box = {};
  ({ options: box.value } = { options });
  box.value.filter = PLAIN_TAIL;
  await run();
}

// The unrelated-object twin keeps the exact lock: the same writes through
// a receiver holding only another object leave the captured one exact.
export async function memberTargetUnrelatedExact() {
  const options = { filter: ACTIVE_LOCKED };
  const other = { filter: PLAIN_TAIL };
  async function run() {
    await query(filtered(options)); // LOCK
  }
  const box = {};
  ({ options: box.value } = { options: other });
  box.value.filter = PLAIN_TAIL;
  await run();
}

// A logical assignment evaluates to either side: the object handed to the
// callee may be the one behind the target exactly as the one behind the
// right side.
export async function logicalAssignmentEscapes() {
  const options = { filter: ACTIVE_LOCKED };
  let copy;
  async function run() {
    await query(filtered(options)); // GAP
  }
  clear(copy ||= options);
  await run();
  function clear(value) {
    value.filter = PLAIN_TAIL;
  }
}

// The unrelated-operand twin keeps the exact lock.
export async function logicalAssignmentUnrelatedExact() {
  const options = { filter: ACTIVE_LOCKED };
  const other = { filter: PLAIN_TAIL };
  let copy;
  async function run() {
    await query(filtered(options)); // LOCK
  }
  clear(copy ||= other);
  await run();
  function clear(value) {
    value.filter = PLAIN_TAIL;
  }
}
