import { query } from "@example/db";
import { filtered, filteredIgnoring } from "../helpers.mts";
import { ACTIVE_LOCKED, PLAIN_TAIL } from "../spread-fragments.mts";

// An object rest collects the remaining keys into a new object whose values
// alias what the source holds: the mutation through one of them reaches
// the captured holder exactly as a direct copy's does.
export async function objectRestDestructuringMutates() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // GAP
  }
  const { ...copy } = { options };
  copy.options.filter = PLAIN_TAIL;
  await run();
}

// The write-free twin keeps the exact lock: the sharing without mutation is
// precisely what the edges exist to leave exact.
export async function objectRestDestructuringPure() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // LOCK
  }
  const { ...copy } = { options };
  void copy;
  await run();
}

// Arguments evaluate in order before the call reads any of them: the
// mutation one argument carries rewrites what the first argument's
// snapshot recorded, so nothing the helper may read is proven.
export async function siblingArgumentMutationUnanalyzable() {
  const options = { filter: ACTIVE_LOCKED };
  await query(filteredIgnoring(options, (options.filter = PLAIN_TAIL) ? true : false)); // GAP
}

// The mutation-free twin keeps the exact lock: a conditional reading what
// nothing rewrites is precisely what the arms agreement answers.
export async function siblingArgumentPureExact() {
  const options = { filter: ACTIVE_LOCKED };
  const on = true;
  await query(filteredIgnoring(options, on ? true : false)); // LOCK
}
