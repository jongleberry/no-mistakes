import { query } from "@example/db";
import { namespaceRows, filtered } from "./helpers.mts";
import { ACTIVE_LOCKED, SECOND_LOCKED } from "./fragments.mts";

declare const on: boolean;

// The ordinary cross-module fragment forms: a namespace member in the helper,
// one object argument, and either/or values copied or destructured before use.
export async function fragmentForms() {
  await query(namespaceRows()); // LOCK
  await query(filtered({ filter: ACTIVE_LOCKED })); // LOCK

  let reassigned = ACTIVE_LOCKED;
  if (on) {
    reassigned = SECOND_LOCKED;
  }
  await query(filtered({ filter: reassigned })); // LOCK

  const chosen = on ? ACTIVE_LOCKED : SECOND_LOCKED;
  await query(filtered({ filter: chosen })); // LOCK

  const conditionalValue = { filter: on ? ACTIVE_LOCKED : SECOND_LOCKED };
  await query(filtered(conditionalValue)); // LOCK

  const conditionalObject = on ? { filter: ACTIVE_LOCKED } : { filter: SECOND_LOCKED };
  const copied = conditionalObject;
  await query(filtered(copied)); // LOCK
  const destructuredObject = on ? { filter: ACTIVE_LOCKED } : { filter: SECOND_LOCKED };
  const { filter } = destructuredObject;
  await query(filtered({ filter })); // LOCK
}
