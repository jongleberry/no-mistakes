import { query } from "@example/db";
import { filtered } from "../helpers.mts";
import { ACTIVE_LOCKED, PLAIN_TAIL } from "../spread-fragments.mts";

// A named function expression's own name binds inside its body: the escape
// through the recursive call reaches the captured holder exactly as any
// declared callee's does.
export async function namedExpressionEscape() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // GAP
  }
  const clear = function mutate(value?: { filter: unknown }) {
    if (value) {
      value.filter = PLAIN_TAIL;
    } else {
      mutate(options);
    }
  };
  clear();
  await run();
}

// A catch binding destructures exactly as a parameter does: its defaulted
// positions evaluate when the thrown value lacks them, so the copy may
// share the default's object and the write reaches the captured holder.
export async function catchDefaultShares() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // GAP
  }
  try {
    throw {};
  } catch ({ copy = options }) {
    copy.filter = PLAIN_TAIL;
  }
  await run();
}

// Creating a callback runs nothing inside it: a call in the body's effect
// belongs to whoever invokes it, so the object around it keeps its exact
// lock.
export async function callbackPropertyStaysExact() {
  const options = {
    filter: ACTIVE_LOCKED,
    onDone: () => console.log("done"),
  };
  await query(filtered(options)); // LOCK
}
