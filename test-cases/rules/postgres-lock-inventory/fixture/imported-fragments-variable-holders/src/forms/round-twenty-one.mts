import { query } from "@example/db";
import { filtered } from "../helpers.mts";
import { ACTIVE_LOCKED, PLAIN_TAIL } from "../spread-fragments.mts";

// A var iterator is the function-scoped binding itself: every iteration
// replaces what it holds, so the use after the loop cannot know it.
export async function varIteratorInvalidates() {
  var filter: unknown = ACTIVE_LOCKED;
  for (var filter of [PLAIN_TAIL]) { break; }
  await query(filtered({ filter })); // GAP
}

// A const iterator shadows per iteration instead, so the outer binding
// keeps exactly what it held.
export async function constIteratorShadows() {
  var filter: unknown = ACTIVE_LOCKED;
  for (const filter of [PLAIN_TAIL]) { break; }
  await query(filtered({ filter })); // LOCK
}

// A destructuring default that mutates its source through a member call
// reorders what the properties after it read, exactly as an explicit write
// in the default does.
export async function destructuringDefaultCallMutates() {
  const options = { filter: ACTIVE_LOCKED };
  const { ignored = Object.assign(options, { filter: PLAIN_TAIL }), filter } = options;
  await query(filtered({ filter })); // GAP
}

// The pure-default twin keeps its exact lock.
export async function destructuringDefaultPure() {
  const options = { filter: ACTIVE_LOCKED };
  const { ignored = 1, filter } = options;
  await query(filtered({ filter })); // LOCK
}

// A bare callee the file declares is unproven: its body may mutate what it
// receives, so the capture inside the nested function cannot know what the
// object holds once the call ran.
export async function bareCalleeMutatesCapture() {
  function clear(value: { filter: unknown }) { value.filter = PLAIN_TAIL; }
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // GAP
  }
  clear(options);
  await run();
}

// The escape-free twin keeps its exact lock.
export async function bareCalleePure() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // LOCK
  }
  await run();
}
