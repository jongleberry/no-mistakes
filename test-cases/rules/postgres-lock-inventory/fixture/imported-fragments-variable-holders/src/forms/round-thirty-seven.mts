import { query } from "@example/db";
import { filtered } from "../helpers.mts";
import { ACTIVE_LOCKED, PLAIN_TAIL } from "../spread-fragments.mts";

// An inline container destructured by assignment shares exactly as the
// declaration form does: the rebind connects the copy to the keyed source.
export async function assignmentDestructuredMutates() {
  const options = { filter: ACTIVE_LOCKED };
  let copy;
  async function run() {
    await query(filtered(options)); // GAP
  }
  ({ options: copy } = { options });
  copy.filter = PLAIN_TAIL;
  await run();
}

// The write-free twin keeps the exact lock: the sharing without mutation is
// precisely what the edges exist to leave exact.
export async function assignmentDestructuredPure() {
  const options = { filter: ACTIVE_LOCKED };
  let copy;
  async function run() {
    await query(filtered(options)); // LOCK
  }
  ({ options: copy } = { options });
  void copy;
  await run();
}

// A nested destructuring pattern rebinds names deep inside it: every one
// may hold what its position of the inline object supplies.
export async function nestedPatternMutates() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // GAP
  }
  const { nested: { copy } } = { nested: { copy: options } };
  copy.filter = PLAIN_TAIL;
  await run();
}

// The write-free twin keeps the exact lock.
export async function nestedPatternPure() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // LOCK
  }
  const { nested: { copy } } = { nested: { copy: options } };
  void copy;
  await run();
}
