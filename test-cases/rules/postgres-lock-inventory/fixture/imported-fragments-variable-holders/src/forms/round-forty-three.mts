import { query } from "@example/db";
import { filtered } from "../helpers.mts";
import { ACTIVE_LOCKED, PLAIN_TAIL } from "../spread-fragments.mts";

// Awaiting a non-thenable returns the object itself, so the awaited
// operand reaches the callee exactly as the bare reference does.
export async function awaitedArgumentMutates() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // GAP
  }
  clear(await options);
  await run();
  function clear(value) {
    value.filter = PLAIN_TAIL;
  }
}

// The unrelated-operand twin keeps the exact lock: awaiting another object
// leaves the captured one exactly as it was.
export async function awaitedArgumentUnrelatedExact() {
  const options = { filter: ACTIVE_LOCKED };
  const other = { filter: PLAIN_TAIL };
  async function run() {
    await query(filtered(options)); // LOCK
  }
  clear(await other);
  await run();
  function clear(value) {
    value.filter = PLAIN_TAIL;
  }
}
