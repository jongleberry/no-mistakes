import { query } from "@example/db";
import { filtered } from "../helpers.mts";
import { ACTIVE_LOCKED, PLAIN_TAIL } from "../spread-fragments.mts";

function clear(value: { filter: unknown }) {
  value.filter = PLAIN_TAIL;
}
declare const on: boolean;

// A conditional selection is code no resolution can prove pure even when
// both arms name a local function: nothing connects what the callee is to
// what it may mutate, so the arguments escape unproven exactly as a
// declared callee's do.
export async function conditionalCalleeMutates() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // GAP
  }
  (on ? clear : clear)(options);
  await run();
}

// The unrelated-argument twin keeps the exact lock: the escape follows the
// argument, so handing the selection another object leaves the captured one
// exactly as it was.
export async function conditionalCalleeUnrelatedPure() {
  const options = { filter: ACTIVE_LOCKED };
  const other = { filter: PLAIN_TAIL };
  async function run() {
    await query(filtered(options)); // LOCK
  }
  (on ? clear : clear)(other);
  await run();
}

// A destructuring default invoking a conditional selection is the same
// unproven invocation: it may mutate the source before the properties after
// the default read.
export async function conditionalCalleeDefaultMutates() {
  const options = { filter: ACTIVE_LOCKED };
  const { ignored = (on ? clear : clear)(options), filter } = options;
  void ignored;
  await query(filtered({ filter })); // GAP
}
