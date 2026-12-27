import { query } from "@example/db";
import { filtered } from "../helpers.mts";
import { ACTIVE_LOCKED, PLAIN_TAIL } from "../spread-fragments.mts";

// A computed destructuring key the analysis cannot read may name any
// property of the inline object: the copy may hold what any value holds.
export async function computedKeyMutates() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // GAP
  }
  const key = "options";
  const { [key]: copy } = { options };
  copy.filter = PLAIN_TAIL;
  await run();
}

// The literal-key twin keeps the exact lock: a resolved key shares only
// its own position, so the unrelated property leaves the capture exact.
export async function literalKeyUnrelatedExact() {
  const options = { filter: ACTIVE_LOCKED };
  const other = { filter: PLAIN_TAIL };
  async function run() {
    await query(filtered(options)); // LOCK
  }
  const key = "options";
  const { [key]: copy } = { options: other };
  copy.filter = PLAIN_TAIL;
  await run();
}

// A destructuring assignment reading an identifier shares the receiver of
// a member target exactly as the inline-literal form does.
export async function identifierSourceMemberMutates() {
  const options = { filter: ACTIVE_LOCKED };
  const source = { options };
  async function run() {
    await query(filtered(options)); // GAP
  }
  const box = {};
  ({ options: box.value } = source);
  box.value.filter = PLAIN_TAIL;
  await run();
}

// The unrelated-source twin keeps the exact lock: a source holding only
// another object leaves the captured one exactly as it was.
export async function identifierSourceUnrelatedExact() {
  const options = { filter: ACTIVE_LOCKED };
  const other = { filter: PLAIN_TAIL };
  const source = { options: other };
  async function run() {
    await query(filtered(options)); // LOCK
  }
  const box = {};
  ({ options: box.value } = source);
  box.value.filter = PLAIN_TAIL;
  await run();
}
