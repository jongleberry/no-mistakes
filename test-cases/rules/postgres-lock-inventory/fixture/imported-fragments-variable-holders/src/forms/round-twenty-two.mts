import { query } from "@example/db";
import { filtered } from "../helpers.mts";
import { ACTIVE_LOCKED, PLAIN_TAIL } from "../spread-fragments.mts";

// An array-pattern var destructuring rebinds the function-scoped binding
// exactly as the object form does, but the positional reads have no key
// classification to settle: what the binding held is unproven after it.
export async function arrayVarDestructuringInvalidates() {
  var filter: unknown = ACTIVE_LOCKED;
  var [filter] = [PLAIN_TAIL];
  await query(filtered({ filter })); // GAP
}

// An array-pattern destructuring of a different binding leaves the
// untouched holder exact: the invalidation is per binding, not per pattern.
export async function arrayVarDestructuringUnrelated() {
  var filter: unknown = ACTIVE_LOCKED;
  var other: unknown;
  var [other] = [PLAIN_TAIL];
  await query(filtered({ filter })); // LOCK
}

// A conditional value in an inline destructuring literal shares the one
// object behind either arm exactly as a bare identifier does: a mutation
// through the source reaches what the extracted copy holds.
export async function conditionalInlineShareAliased(on: boolean) {
  const inner = { filter: ACTIVE_LOCKED };
  const { inner: copy } = { inner: on ? inner : inner };
  inner.filter = PLAIN_TAIL;
  await query(filtered(copy)); // GAP
}

// The write-free twin keeps the exact lock: the conditional's sharing
// without mutation is precisely what the edges exist to leave exact.
export async function conditionalInlineSharePure(on: boolean) {
  const inner = { filter: ACTIVE_LOCKED };
  const { inner: copy } = { inner: on ? inner : inner };
  await query(filtered(copy)); // LOCK
}

// A destructuring default that calls a local function mutating its argument
// reorders what the properties after it read, exactly as a member call in
// the default does: the bare callee is unproven in the same way the escape
// scan answers.
export async function destructuringDefaultLocalCallMutates() {
  function clear(value: { filter: unknown }) { value.filter = PLAIN_TAIL; }
  const options = { filter: ACTIVE_LOCKED };
  const { ignored = clear(options), filter } = options;
  await query(filtered({ filter })); // GAP
}

// A default calling an imported helper stays exact: the import is the
// analyzable boundary the scan exempts.
export async function destructuringDefaultImportedCall() {
  const options = { filter: ACTIVE_LOCKED };
  const { ignored = filtered({}), filter } = options;
  await query(filtered({ filter })); // LOCK
}
