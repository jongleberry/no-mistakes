import { query } from "@example/db";
import { filtered } from "../helpers.mts";
import { ACTIVE_LOCKED } from "../spread-fragments.mts";

declare const PLAIN_TAIL: any;
declare function work(): Promise<void>;

// Destructuring inside the nested function reads its source across the
// function boundary exactly as copying does, so a member write anywhere on
// the object makes what it captured unproven.
export async function destructuredInsideNested() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    const { filter } = options;
    await query(filtered({ filter })); // GAP
  }
  options.filter = PLAIN_TAIL;
  await run();
}

// Without a member write the destructured property is the one the
// declaration made, so the use still reads its exact lock.
export async function destructuredInsideNestedUnmutated() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    const { filter } = options;
    await query(filtered({ filter })); // LOCK
  }
  await run();
}

// A let without an initializer is still rebindable: the replacement before
// the invocation is invisible at the declaration, so the deferred read
// cannot know which object it sees.
export async function letReplacedBeforeInvocation() {
  let options;
  options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // GAP
  }
  options = { filter: PLAIN_TAIL };
  await run();
}

// A catch handler may never run — when the try block succeeds the
// assignment inside it never happens — so what the binding holds after is
// the merge of both paths, not the overwrite.
export async function catchAssignsFragment() {
  let filter: unknown = PLAIN_TAIL;
  try {
    await work();
  } catch {
    filter = ACTIVE_LOCKED;
  }
  await query(filtered({ filter })); // GAP
}

// A repeated var initializer executes as an assignment where it stands, so
// the fragment the earlier assignment installed is certainly gone.
export async function repeatedVarReplacesOpaque() {
  var filter: unknown;
  filter = ACTIVE_LOCKED;
  var filter = PLAIN_TAIL;
  await query(filtered({ filter }));
}

// The same execution installs what an initial assignment never recorded:
// the repeated initializer's fragment is the value the use provably sees.
export async function repeatedVarInstallsFragment() {
  var filter: unknown;
  filter = null;
  var filter = ACTIVE_LOCKED;
  await query(filtered({ filter })); // LOCK
}
