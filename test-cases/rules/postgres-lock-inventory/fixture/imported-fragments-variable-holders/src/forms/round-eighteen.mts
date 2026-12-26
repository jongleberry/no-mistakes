import { query } from "@example/db";
import { filtered } from "../helpers.mts";
import { ACTIVE_LOCKED, PLAIN_TAIL, SECOND_LOCKED } from "../spread-fragments.mts";

// A member target nested in a destructuring assignment writes the object
// behind its root exactly as a direct member assignment does, so the
// capture inside the nested function cannot know what it holds.
export async function destructuringTargetMutates() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // GAP
  }
  ({ filter: options.filter } = { filter: PLAIN_TAIL });
  await run();
}

// A destructuring assignment that writes no member of the object leaves the
// capture exact, so the use still reads its exact lock.
export async function destructuringTargetPure() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // LOCK
  }
  let other = { filter: PLAIN_TAIL };
  ({ filter: other.filter } = { filter: PLAIN_TAIL });
  await run();
}

// An initialized var destructuring reuses its binding exactly as a plain
// var does: the replacement executes where it stands, so the lock the
// earlier assignment installed is certainly gone.
export async function varDestructuringReplaces() {
  var filter: unknown;
  filter = ACTIVE_LOCKED;
  var { filter } = { filter: PLAIN_TAIL };
  await query(filtered({ filter }));
}

// The same execution installs what an initial assignment never recorded:
// the destructured fragment is the value the use provably sees.
export async function varDestructuringInstalls() {
  var filter: unknown;
  filter = null;
  var { filter } = { filter: SECOND_LOCKED };
  await query(filtered({ filter })); // LOCK
}

// A conditional's test evaluates before either arm: one that rebinds what
// the arms read makes their merged classification unproven whatever they
// agree on.
export async function conditionalTestWrites() {
  let filter: unknown = ACTIVE_LOCKED;
  await query(filtered((filter = PLAIN_TAIL) ? { filter } : { filter })); // GAP
}

// A write-free test leaves the arm merge exact, so the use still reads its
// exact lock.
export async function conditionalTestPure() {
  let filter: unknown = ACTIVE_LOCKED;
  const on = true;
  await query(filtered(on ? { filter } : { filter })); // LOCK
}
