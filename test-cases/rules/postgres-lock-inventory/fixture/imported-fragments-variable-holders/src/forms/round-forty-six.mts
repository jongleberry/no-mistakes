import { query } from "@example/db";
import { filtered } from "../helpers.mts";
import { ACTIVE_LOCKED, PLAIN_TAIL } from "../spread-fragments.mts";

// A defaulted parameter may hold the default's object exactly as a
// defaulted destructuring binding does: the argumentless call passes the
// one object options holds to the mutation.
export async function parameterDefaultMutates() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // GAP
  }
  clear();
  await run();
  function clear(value = options) {
    value.filter = PLAIN_TAIL;
  }
}

// The unrelated-default twin keeps the exact lock: defaulting to another
// object leaves the captured one exactly as it was.
export async function parameterDefaultUnrelatedExact() {
  const options = { filter: ACTIVE_LOCKED };
  const other = { filter: PLAIN_TAIL };
  async function run() {
    await query(filtered(options)); // LOCK
  }
  clear();
  await run();
  function clear(value = other) {
    value.filter = PLAIN_TAIL;
  }
}
