import { query } from "@example/db";
import { filtered, nestedFiltered } from "../helpers.mts";
import { ACTIVE_LOCKED, PLAIN_TAIL } from "../spread-fragments.mts";

// A defaulted assignment position supplies its own object when the source
// key is absent, whatever the right side is: the copy may hold the
// default's object even when nothing the source holds connects them.
export async function assignmentDefaultMutates() {
  const options = { filter: ACTIVE_LOCKED };
  let copy;
  async function run() {
    await query(filtered(options)); // GAP
  }
  ({ missing: copy = options } = {});
  copy.filter = PLAIN_TAIL;
  await run();
}

// The write-free twin keeps the exact lock.
export async function assignmentDefaultPure() {
  const options = { filter: ACTIVE_LOCKED };
  let copy;
  async function run() {
    await query(filtered(options)); // LOCK
  }
  ({ missing: copy = options } = {});
  void copy;
  await run();
}

// An object rest assignment collects the remaining keys into a new object
// whose values alias what the inline object holds.
export async function assignmentObjectRestMutates() {
  const options = { filter: ACTIVE_LOCKED };
  let copy;
  async function run() {
    await query(filtered(options)); // GAP
  }
  ({ ...copy } = { options });
  copy.options.filter = PLAIN_TAIL;
  await run();
}

// The write-free twin keeps the exact lock.
export async function assignmentObjectRestPure() {
  const options = { filter: ACTIVE_LOCKED };
  let copy;
  async function run() {
    await query(filtered(options)); // LOCK
  }
  ({ ...copy } = { options });
  void copy;
  await run();
}

// An array rest assignment collects the positions past the named ones into
// a new array whose elements alias what the inline array holds.
export async function assignmentArrayRestMutates() {
  const options = { filter: ACTIVE_LOCKED };
  let copies;
  async function run() {
    await query(filtered(options)); // GAP
  }
  [...copies] = [options];
  copies[0].filter = PLAIN_TAIL;
  await run();
}

// The write-free twin keeps the exact lock.
export async function assignmentArrayRestPure() {
  const options = { filter: ACTIVE_LOCKED };
  let copies;
  async function run() {
    await query(filtered(options)); // LOCK
  }
  [...copies] = [options];
  void copies;
  await run();
}

// A mutation one property of a container argument carries rewrites what a
// sibling property's snapshot already recorded, so the call cannot
// classify.
export async function containerArgumentMutationGaps() {
  const options = { filter: ACTIVE_LOCKED };
  await query(nestedFiltered({ inner: options, ignored: (options.filter = PLAIN_TAIL) ? true : false })); // GAP
}

// The mutation-free twin keeps the exact lock: the same container handed
// the same objects without the write is precisely what the guard leaves
// exact.
export async function containerArgumentPureExact() {
  const options = { filter: ACTIVE_LOCKED };
  await query(nestedFiltered({ inner: options, ignored: false })); // LOCK
}
