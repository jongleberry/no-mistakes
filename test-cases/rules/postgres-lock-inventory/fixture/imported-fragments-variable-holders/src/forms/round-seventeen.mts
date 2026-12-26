import { query } from "@example/db";
import { filtered } from "../helpers.mts";
import { ACTIVE_LOCKED, PLAIN_TAIL } from "../spread-fragments.mts";

// A write inside a nested destructuring pattern's default evaluates in
// pattern order interleaved with the reads exactly as a top-level default
// does, so nothing the pattern captures is proven.
export async function nestedPatternWrite() {
  const options = { ignored: { x: undefined as unknown }, filter: ACTIVE_LOCKED };
  const { ignored: { x = (options.filter = PLAIN_TAIL) }, filter } = options;
  await query(filtered({ filter })); // GAP
}

// The write-free twin keeps its exact lock.
export async function nestedPatternPure() {
  const options = { ignored: { x: undefined as unknown }, filter: ACTIVE_LOCKED };
  const { ignored: { x = 1 }, filter } = options;
  await query(filtered({ filter })); // LOCK
}

// A delete removes the property exactly as writing it replaces it, so a
// capture inside the nested function cannot know what the object holds when
// the invocation runs.
export async function deleteBeforeInvocation() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // GAP
  }
  delete options.filter;
  await run();
}

// Without the delete the deferred read sees the one object the declaration
// made, so the use still reads its exact lock.
export async function noDeleteBeforeInvocation() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // LOCK
  }
  await run();
}

// The alias is declared after the nested function, but the capture check
// answers before that declaration walks: the program-wide share scan still
// connects the mutation through the copy to the source.
export async function lateAliasMutation() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // GAP
  }
  const copy = options;
  copy.filter = PLAIN_TAIL;
  await run();
}

// Without the write the deferred read sees the one object the declaration
// made even with the late copy, so the use still reads its exact lock.
export async function lateAliasUnmutated() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // LOCK
  }
  const copy = options;
  void copy;
  await run();
}
