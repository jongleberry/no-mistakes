import { query } from "@example/db";
import { filtered } from "../helpers.mts";
import { ACTIVE_LOCKED, PLAIN_TAIL } from "../spread-fragments.mts";

// A destructuring assignment reading a member-valued source rebinds its
// names exactly as the declaration form does: what the selection holds is
// part of the root's properties.
export async function assignmentMemberSourceMutates() {
  const options = { filter: ACTIVE_LOCKED };
  const box = { nested: { copy: options } };
  let copy;
  async function run() {
    await query(filtered(options)); // GAP
  }
  ({ copy } = box.nested);
  copy.filter = PLAIN_TAIL;
  await run();
}

// The write-free twin keeps the exact lock.
export async function assignmentMemberSourcePure() {
  const options = { filter: ACTIVE_LOCKED };
  const box = { nested: { copy: options } };
  let copy;
  async function run() {
    await query(filtered(options)); // LOCK
  }
  ({ copy } = box.nested);
  void copy;
  await run();
}

// A nested assignment target rebinds names deep inside it: every one may
// hold what its position of the inline container supplies.
export async function nestedAssignmentTargetMutates() {
  const options = { filter: ACTIVE_LOCKED };
  let copy;
  async function run() {
    await query(filtered(options)); // GAP
  }
  ({ nested: { copy } } = { nested: { copy: options } });
  copy.filter = PLAIN_TAIL;
  await run();
}

// The write-free twin keeps the exact lock.
export async function nestedAssignmentTargetPure() {
  const options = { filter: ACTIVE_LOCKED };
  let copy;
  async function run() {
    await query(filtered(options)); // LOCK
  }
  ({ nested: { copy } } = { nested: { copy: options } });
  void copy;
  await run();
}
