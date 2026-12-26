import { query } from "@example/db";
import { filtered } from "../helpers.mts";
import { ACTIVE_LOCKED } from "../spread-fragments.mts";

declare const PLAIN_TAIL: any;

// A member write anywhere on the object means a read inside a nested
// function cannot know whether the mutation ran before the invocation:
// what the deferred query sees is unproven.
export async function capturedMutatedObject() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // GAP
  }
  options.filter = PLAIN_TAIL;
  await run();
}

// Without any member write the object behind a const is the object at the
// declaration, so the deferred read still reads its exact lock.
export async function capturedUnmutatedObject() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // LOCK
  }
  await run();
}

// A direct use is not deferred, but the member write still poisons the
// holder itself: what the object holds after it is unproven, so the use
// reports unresolved on its own without any capture machinery.
export async function directUseAfterMutation() {
  const options = { filter: ACTIVE_LOCKED };
  options.filter = PLAIN_TAIL;
  await query(filtered(options)); // GAP
}

// A destructuring default evaluates before the properties after it read:
// one that mutates the source makes what they captured unproven.
export async function destructuredDefaultMutates() {
  const options = { filter: ACTIVE_LOCKED };
  const { ignored = (options.filter = PLAIN_TAIL), filter } = options;
  await query(filtered({ filter })); // GAP
}

// A write-free default changes nothing the later properties capture, so the
// destructured fragment still reads its exact lock.
export async function destructuredDefaultPure() {
  const options = { filter: ACTIVE_LOCKED };
  const { ignored = 1, filter } = options;
  await query(filtered({ filter })); // LOCK
}
