import { query } from "@example/db";
import { filtered, ImportedBox } from "../helpers.mts";
import { ACTIVE_LOCKED, PLAIN_TAIL } from "../spread-fragments.mts";

// An object-rest var replacement rebinds its binding to the fresh object
// the rest collects: what the binding held is unproven after it exactly as
// the keyed positions answer.
export async function varObjectRestInvalidates() {
  var filter: unknown = ACTIVE_LOCKED;
  var { ...filter } = {};
  await query(filtered({ filter })); // GAP
}

// A rest binding of a different name leaves the untouched holder exact:
// the invalidation is per binding, not per pattern.
export async function varObjectRestUnrelated() {
  var filter: unknown = ACTIVE_LOCKED;
  var rest: unknown;
  var { ...rest } = {};
  void rest;
  await query(filtered({ filter })); // LOCK
}

function clearValue(value: { filter: unknown }) {
  value.filter = PLAIN_TAIL;
}

// A spread argument hands the callee the operand's elements exactly as
// direct arguments do: the local callee may mutate the object behind
// `...[options]`, and the deferred read is unproven after it.
export async function spreadArgumentEscapeMutates() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // GAP
  }
  clearValue(...[options]);
  await run();
}

// The twin whose spread hands a different object keeps the exact lock.
export async function spreadArgumentEscapePure() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // LOCK
  }
  clearValue(...[{ filter: PLAIN_TAIL }]);
  await run();
}

class Clear {
  constructor(value: { filter: unknown }) {
    value.filter = PLAIN_TAIL;
  }
}

// A destructuring default invoking a constructor the file declares is the
// same unproven bare callee as a function call: the construction may
// mutate the source before the properties after it read.
export async function destructuringDefaultConstructorMutates() {
  const options = { filter: ACTIVE_LOCKED };
  const { ignored = new Clear(options), filter } = options;
  await query(filtered({ filter })); // GAP
}

// The twin invoking an imported constructor stays exact: the import is
// the analyzable boundary the scan exempts, exactly as the imported
// function callee answers.
export async function destructuringDefaultConstructorPure() {
  const options = { filter: ACTIVE_LOCKED };
  const { ignored = new ImportedBox(options), filter } = options;
  await query(filtered({ filter })); // LOCK
}
