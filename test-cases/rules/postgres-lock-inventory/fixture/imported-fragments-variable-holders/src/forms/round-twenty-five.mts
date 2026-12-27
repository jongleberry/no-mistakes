import { query } from "@example/db";
import { filtered } from "../helpers.mts";
import { ACTIVE_LOCKED, PLAIN_TAIL } from "../spread-fragments.mts";

// A member-valued alias shares the object behind the member exactly as a
// bare copy does: `copy` is the one object `box.options` holds, so the
// mutation through it reaches the captured holder through the container's
// own edge.
export async function memberValuedAliasMutates() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // GAP
  }
  const box = { options };
  const copy = box.options;
  copy.filter = PLAIN_TAIL;
  await run();
}

// The write-free twin keeps the exact lock: the member-valued sharing
// without mutation is precisely what the edges exist to leave exact.
export async function memberValuedAliasPure() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // LOCK
  }
  const box = { options };
  const copy = box.options;
  void copy;
  await run();
}

class Clear {
  constructor(value: { filter: unknown }) {
    value.filter = PLAIN_TAIL;
  }
}
const ctors = { Clear };

// A constructor behind a member is no more followable than a bare one: the
// destructuring default invoking it may mutate the source before the
// properties after it read.
export async function memberConstructorMutates() {
  const options = { filter: ACTIVE_LOCKED };
  const { ignored = new ctors.Clear(options), filter } = options;
  await query(filtered({ filter })); // GAP
}

// The twin whose default only reads the member keeps the exact lock: the
// scan fires on construction, not on the access itself.
export async function memberAccessDefaultPure() {
  const options = { filter: ACTIVE_LOCKED };
  const { ignored = ctors.Clear, filter } = options;
  void ignored;
  await query(filtered({ filter })); // LOCK
}

// A nested array-rest binding's default evaluates before the properties
// after it read exactly as a keyed position's does: one that writes the
// source reorders what the capture saw.
export async function arrayRestDefaultMutates() {
  const options = { ignored: [] as unknown[], filter: ACTIVE_LOCKED };
  const { ignored: [...{ x = (options.filter = PLAIN_TAIL) }], filter } = options;
  void x;
  await query(filtered({ filter })); // GAP
}

// The write-free twin keeps the exact lock: the nested rest binding
// without a write is what the scan must leave exact.
export async function arrayRestDefaultPure() {
  const options = { ignored: [] as unknown[], filter: ACTIVE_LOCKED };
  const { ignored: [...{ x = 1 }], filter } = options;
  void x;
  await query(filtered({ filter })); // LOCK
}
