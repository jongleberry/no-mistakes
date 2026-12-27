import { query } from "@example/db";
import { filtered } from "../helpers.mts";
import { ACTIVE_LOCKED, PLAIN_TAIL } from "../spread-fragments.mts";

// A computed property in the source object may supply the destructured
// key: the copy may hold what its value holds exactly as a spread's.
export async function computedSourceMutates() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // GAP
  }
  const key = "options";
  const { options: copy } = { [key]: options };
  copy.filter = PLAIN_TAIL;
  await run();
}

// The unrelated-value twin keeps the exact lock: a computed property
// holding only another object leaves the captured one exactly as it was.
export async function computedSourceUnrelatedExact() {
  const options = { filter: ACTIVE_LOCKED };
  const other = { filter: PLAIN_TAIL };
  async function run() {
    await query(filtered(options)); // LOCK
  }
  const key = "options";
  const { options: copy } = { [key]: other };
  copy.filter = PLAIN_TAIL;
  await run();
}

// A for-of assignment target is the assignment it is: its defaulted
// positions supply their own object exactly as the declaration form's do.
export async function loopTargetDefaultMutates() {
  const options = { filter: ACTIVE_LOCKED };
  let copy;
  async function run() {
    await query(filtered(options)); // GAP
  }
  for ({ missing: copy = options } of [{}]) {
    copy.filter = PLAIN_TAIL;
  }
  await run();
}

// The unrelated-default twin keeps the exact lock: a default holding only
// another object leaves the captured one exactly as it was.
export async function loopTargetDefaultUnrelatedExact() {
  const options = { filter: ACTIVE_LOCKED };
  const other = { filter: PLAIN_TAIL };
  let copy;
  async function run() {
    await query(filtered(options)); // LOCK
  }
  for ({ missing: copy = other } of [{}]) {
    copy.filter = PLAIN_TAIL;
  }
  await run();
}
