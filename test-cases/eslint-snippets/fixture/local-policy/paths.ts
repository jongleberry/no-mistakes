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
