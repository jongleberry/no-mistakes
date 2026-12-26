import { query } from "@example/db";
import { filtered } from "../helpers.mts";
import { ACTIVE_LOCKED, PLAIN_TAIL } from "../spread-fragments.mts";

// A repeated var destructuring whose replacement is proven plain ends the
// fragment exactly as a plain assignment does: the value is certainly gone,
// so the use settles silent rather than unresolved.
export async function varPlainDestructuringClears() {
  var filter: unknown = ACTIVE_LOCKED;
  var { filter } = { filter: 42 };
  await query(filtered({ filter }));
}

// A repeated var destructuring whose replacement cannot be judged leaves
// what the binding held unproven, so the use is unresolved rather than
// locked or silent.
export async function varOpaqueDestructuringInvalidates(source: unknown) {
  var filter: unknown = ACTIVE_LOCKED;
  var { filter } = source as { filter: unknown };
  await query(filtered({ filter })); // GAP
}

// A var destructuring in a nested block rebinds the function-scoped
// binding, so the record must land in the frame that owns it — the plain
// replacement ends the fragment wherever the declaration physically stands.
export async function blockVarDestructuringClears() {
  var filter: unknown = ACTIVE_LOCKED;
  {
    var { filter } = { filter: 42 };
  }
  await query(filtered({ filter }));
}

// Destructuring an inline literal's property shares the one object behind
// it exactly as copying does: a mutation through the source reaches what
// the extracted object holds, so the use is unresolved.
export async function inlineDestructuringAliased() {
  const inner = { filter: ACTIVE_LOCKED };
  const { inner: copy } = { inner };
  inner.filter = PLAIN_TAIL;
  await query(filtered(copy)); // GAP
}

// The write-free twin keeps the exact lock: sharing without mutation is
// precisely what the edge exists to leave exact.
export async function inlineDestructuringPure() {
  const inner = { filter: ACTIVE_LOCKED };
  const { inner: copy } = { inner };
  await query(filtered(copy)); // LOCK
}

// An object passed to a member call may be mutated through it exactly as an
// explicit member write mutates it, so the capture inside the nested
// function cannot know what it holds.
export async function callEscapeMutatesCapture() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // GAP
  }
  Object.assign(options, { filter: PLAIN_TAIL });
  await run();
}

// The escape-free twin keeps its exact lock.
export async function callEscapePure() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // LOCK
  }
  await run();
}
