import { query } from "@example/db";
import { filtered } from "../helpers.mts";
import { ACTIVE_LOCKED, PLAIN_TAIL } from "../spread-fragments.mts";

// A destructuring assignment rebinds its names exactly as the declaration
// form does: `copy` shares the one object behind the source's property, so
// the mutation through it reaches the captured holder through the edges.
export async function destructuringAssignmentMutates() {
  const options = { filter: ACTIVE_LOCKED };
  const box = { options };
  let copy: { filter: unknown };
  async function run() {
    await query(filtered(options)); // GAP
  }
  ({ options: copy } = box);
  copy.filter = PLAIN_TAIL;
  await run();
}

// The write-free twin keeps the exact lock: the sharing without mutation is
// precisely what the edges exist to leave exact.
export async function destructuringAssignmentPure() {
  const options = { filter: ACTIVE_LOCKED };
  const box = { options };
  let copy: { filter: unknown };
  async function run() {
    await query(filtered(options)); // LOCK
  }
  ({ options: copy } = box);
  void copy;
  await run();
}

function clear(value: { filter: unknown }) {
  value.filter = PLAIN_TAIL;
}

// A sequence evaluates to its final operand: `(0, options)` passes the one
// object `options` holds to the callee exactly as the bare reference does.
export async function sequenceArgumentMutates() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // GAP
  }
  clear((0, options));
  await run();
}

// The unrelated-argument twin keeps the exact lock: the sequence passing
// another object leaves the captured one exactly as it was.
export async function sequenceArgumentUnrelatedPure() {
  const options = { filter: ACTIVE_LOCKED };
  const other = { filter: PLAIN_TAIL };
  async function run() {
    await query(filtered(options)); // LOCK
  }
  clear((0, other));
  await run();
}
