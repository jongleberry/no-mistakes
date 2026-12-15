import { loom as spin } from "weaving";

let selected = () => {};
function clear() { selected = null; }
function select() {
  clear();
  selected ??= spin;
  return selected;
}
select()();

let untouched = () => {};
function unused() { untouched = null; }
function keep() {
  clear();
  untouched ??= spin;
  return untouched;
}
keep()();

function wrap(early) {
  let captured = spin;
  const pick = () => captured;
  if (early) return pick;
  captured = local;
  return pick;
}
wrap(true)()();
wrap(false)()();
wrap(unknown)()();

let restored = () => {};
function reset() { restored = null; }
function restore() { restored = () => {}; }
function retain() {
  reset();
  restore();
  restored ??= spin;
  return restored;
}
retain()();

let alternate = () => {};
const disable = () => alternate = false;
function choose() {
  disable();
  alternate ||= spin;
  return alternate;
}
choose()();

function inverted(skip) {
  let captured = spin;
  const pick = () => captured;
  if (!skip) { return pick; }
  captured = local;
  return pick;
}
inverted(false)()();
inverted(true)()();

function uncertain(early) {
  let captured = local;
  const pick = () => captured;
  if (early) return pick;
  captured = spin;
  return pick;
}
uncertain(unknown)()();

let stable = () => {};
function maybeClear() { if (ready) stable = null; }
function guarded() {
  maybeClear();
  stable ??= spin;
  return stable;
}
guarded()();

let active = true;
function cleanup() {
  try { return spin; } finally { active = false; }
}
cleanup()();

function skipWrite(early) {
  let captured = local;
  const pick = () => captured;
  if (early) { captured = spin; } else return pick;
  captured = local;
  return pick;
}
skipWrite(false)()();

function chooseBound(flag) {
  if (flag) return spin;
  return local;
}
const bound = chooseBound.bind(null, true);
bound(false)();
chooseBound.bind(null, false)(true)();
chooseBound.bind(null, ...flags)(true)();

function cleanedClosure() {
  let captured = spin;
  const pick = () => captured;
  try { return pick; } finally { captured = local; }
}
cleanedClosure()()();

function acrossBlocks() {
  let factory = spin;
  { factory = local; }
  { return factory; }
}
acrossBlocks()();

function nestedBlocks() {
  let factory = local;
  { { factory = spin; } }
  { return factory; }
}
nestedBlocks()();

let preserved = spin;
((skip) => { { if (skip) return; preserved = local; } })(true);
preserved();

let overwritten = spin;
((skip) => { { if (skip) return; overwritten = local; } })(false);
overwritten();

let neverAssigned = local;
((skip) => { { if (skip) return; neverAssigned = spin; } })(true);
neverAssigned();

let unresolved = spin;
((skip) => { { if (skip) return; unresolved = local; } })(unknown);
unresolved();

let nestedReturn = spin;
(() => { { if (true) return; (() => { nestedReturn = local; })(); } })();
nestedReturn();

let skippedAssignment = local;
(() => { return; skippedAssignment = spin; })();
skippedAssignment();

let alwaysKept = spin;
((flag) => { if (flag) return; return; alwaysKept = local; })(unknown);
alwaysKept();

let outside = spin;
(() => { return; ((flag) => { if (flag) return; outside = local; })(unknown); })();
outside();

let cleaned = local;
(() => { try { return; } finally { cleaned = spin; } })();
cleaned();

let untouchedCleanup = local;
(() => { try { return; } finally { return; untouchedCleanup = spin; } })();
untouchedCleanup();

let replacedInCleanup = spin;
(() => { try { return; } finally { replacedInCleanup = local; } })();
replacedInCleanup();

let branchCleanup = local;
((replace) => {
  try { return; } finally { if (replace) branchCleanup = spin; else return; }
})(false);
branchCleanup();

let activeCleanup = local;
((replace) => {
  try { return; } finally { if (replace) activeCleanup = spin; else return; }
})(true);
activeCleanup();

let localCleanup = null;
(() => { try { localCleanup = () => {}; return; } finally { localCleanup ??= spin; } })();
localCleanup();

let nullCleanup = local;
(() => { try { nullCleanup = null; return; } finally { nullCleanup ??= spin; } })();
nullCleanup();

let maybeCleanup = local;
(() => { try { if (flag) maybeCleanup = null; return; } finally { maybeCleanup ??= spin; } })();
maybeCleanup();
