import { query } from "@example/db";
import { filtered } from "../helpers.mts";
import { ACTIVE_LOCKED, PLAIN_TAIL } from "../spread-fragments.mts";

// A function literal invoked in place is code the file itself contains: its
// body may mutate what it receives exactly as a declared callee's may, and
// no name resolution connects its parameter to the argument, so the
// argument escapes unproven.
export async function immediatelyInvokedMutates() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // GAP
  }
  ((value: { filter: unknown }) => {
    value.filter = PLAIN_TAIL;
  })(options);
  await run();
}

// The unrelated-argument twin keeps the exact lock: the escape follows the
// argument, so handing the literal another object leaves the captured one
// exactly as it was.
export async function immediatelyInvokedUnrelatedPure() {
  const options = { filter: ACTIVE_LOCKED };
  const other = { filter: PLAIN_TAIL };
  async function run() {
    await query(filtered(options)); // LOCK
  }
  ((value: { filter: unknown }) => {
    value.filter = PLAIN_TAIL;
  })(other);
  await run();
}

// A destructuring default invoking a function literal in place is the same
// unproven invocation: it may mutate the source before the properties after
// the default read.
export async function immediatelyInvokedDefaultMutates() {
  const options = { filter: ACTIVE_LOCKED };
  const {
    ignored = ((value: { filter: unknown }) => {
      value.filter = PLAIN_TAIL;
    })(options),
    filter,
  } = options;
  void ignored;
  await query(filtered({ filter })); // GAP
}

// The write-free scan twin keeps the exact lock: the default reading the
// source without invoking anything is what the scan must leave exact.
export async function plainDefaultReadsPure() {
  const options = { filter: ACTIVE_LOCKED };
  const { ignored = options.filter, filter } = options;
  void ignored;
  await query(filtered({ filter })); // LOCK
}
