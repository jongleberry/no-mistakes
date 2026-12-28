import { query } from "@example/db";
import { filtered, memberFiltered } from "../helpers.mts";
import {
  ACTIVE_LOCKED,
  filter as DESTRUCTURED_LOCKED,
  LATE_LOCKED,
  PLAIN_TAIL,
} from "../spread-fragments.mts";

// A var object-pattern replacement with a default rebinds the binding to
// whatever the default yields when the key is missing: the pattern is not
// an identifier-only write, so what the binding held is unproven after it.
export async function varPatternDefaultInvalidates() {
  var filter: unknown = ACTIVE_LOCKED;
  var { filter = PLAIN_TAIL } = {};
  await query(filtered({ filter })); // GAP
}

// A nested object pattern rebinds the same way: the binding the inner
// pattern reuses cannot be classified either.
export async function varPatternNestedInvalidates() {
  var filter: unknown = ACTIVE_LOCKED;
  var { nested: { filter } = { filter: PLAIN_TAIL } } = {};
  await query(filtered({ filter })); // GAP
}

function clearBox(box: { options: { filter: unknown } }) {
  box.options.filter = PLAIN_TAIL;
}

// An escaped holder inside an inline container argument is no less shared
// than a bare one: the local callee may mutate the object behind
// `{ options }` exactly as it may the object behind `options`, and the
// deferred read inside the nested run is unproven after it.
export async function inlineContainerEscapeMutates() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // GAP
  }
  clearBox({ options });
  await run();
}

// The twin whose container shares nothing keeps the exact lock: the scan
// discriminates what the container actually holds.
export async function inlineContainerEscapePure() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // LOCK
  }
  clearBox({ options: { filter: PLAIN_TAIL } });
  await run();
}

// A spread operand shares what it spreads: `box.options` is the one object
// the inline container held, so the mutation through it reaches the
// captured holder exactly as a direct alias does.
export async function spreadOperandShareMutates() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // GAP
  }
  const box = { ...{ options } };
  box.options.filter = PLAIN_TAIL;
  await run();
}

// The write-free twin keeps the exact lock: the sharing edge without a
// mutation is precisely what the scan must leave exact.
export async function spreadOperandSharePure() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // LOCK
  }
  const box = { ...{ options } };
  void box;
  await run();
}

class Clear {
  constructor(value: { filter: unknown }) {
    value.filter = PLAIN_TAIL;
  }
}

// A constructor the file declares may mutate every argument it is handed:
// the deferred read inside the nested run is unproven after it exactly as
// the bare-callee escape answers.
export async function constructorEscapeMutates() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // GAP
  }
  new Clear(options);
  await run();
}

// A constructor handed a different object shares nothing: the capture
// keeps the exact lock.
export async function constructorEscapeUnrelated() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // LOCK
  }
  new Clear({ filter: PLAIN_TAIL });
  await run();
}

// A var replacement publishes after its initializer walks, so the query
// inside the initializer reads the previous plain value: the executed
// query is lock-free exactly as the previous binding says.
export async function varReplacementReadsPlain() {
  var options = { filter: PLAIN_TAIL };
  var options = { ignored: query(filtered(options)), filter: ACTIVE_LOCKED };
  void options;
}

// The twin with the previous value locking keeps its lock: the query
// inside the initializer is classified by what the binding held when the
// initializer evaluated, not by what the replacement installs.
export async function varReplacementReadsLocked() {
  var options = { filter: ACTIVE_LOCKED };
  var options = { ignored: query(filtered(options)), filter: PLAIN_TAIL }; // LOCK
  void options;
}

// An exported mutable binding assigned its fragment after the declaration
// may hold the lock at runtime, but the importer cannot recover what the
// assignment installed: the query is unanalyzable rather than silently
// binding the fragment as an ordinary value.
export async function exportLateAssignmentUnanalyzable() {
  await query(filtered({ filter: LATE_LOCKED })); // GAP
}

// A destructuring assignment to the exported mutable binding must leave the
// same evidence: the importer still cannot prove the installed value, but it
// must not bind a possible fragment as an ordinary scalar silently.
export async function exportDestructuredAssignmentUnanalyzable() {
  await query(filtered({ filter: DESTRUCTURED_LOCKED })); // GAP
}

// A helper that reads the fragment through a member rather than destructuring
// its parameter is where missing export evidence would bind the lock away.
export async function exportDestructuredAssignmentMemberUnanalyzable() {
  await query(memberFiltered({ filter: DESTRUCTURED_LOCKED })); // GAP
}
