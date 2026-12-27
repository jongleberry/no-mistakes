import { query } from "@example/db";
import { filtered } from "../helpers.mts";
import { ACTIVE_LOCKED } from "../spread-fragments.mts";

declare const PLAIN_TAIL: any;

// A parameter shadows the import, so the copy records the parameter's
// value — opaque input, exactly as a direct parameter use is — never the
// exporting module's locking fragment.
export async function shadowedImportCopy(ACTIVE_LOCKED: unknown) {
  const filter = ACTIVE_LOCKED;
  await query(filtered({ filter }));
}

// Without a shadow the copy is the import, and the use reads its exact
// lock.
export async function unshadowedImportCopy() {
  const filter = ACTIVE_LOCKED;
  await query(filtered({ filter })); // LOCK
}

// A member write through one alias mutates the one object behind them all,
// so a read across a function boundary cannot know what the invocation
// sees even when the write never names the read one.
export async function aliasMutatedCapture() {
  const options = { filter: ACTIVE_LOCKED };
  const copy = options;
  async function run() {
    await query(filtered(options)); // GAP
  }
  copy.filter = PLAIN_TAIL;
  await run();
}

// Without a member write through any alias the object behind a const is
// the object at the declaration, so the deferred read still reads its
// exact lock.
export async function aliasUnmutatedCapture() {
  const options = { filter: ACTIVE_LOCKED };
  const copy = options;
  async function run() {
    await query(filtered(options)); // LOCK
  }
  await run();
}
