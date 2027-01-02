function load() { return fetch("/load"); }

export function Member(flag) {
  let h = { a: () => null };
  if (flag) h = { a: load };
  return h.a();
}

export function Argument(flag, consume) {
  let h = { a: load };
  if (flag) h = { a: () => null };
  return consume(h.a);
}

export function Helper(flag) {
  function invoke(fn) { return fn(); }
  let h = { a: load };
  if (flag) h = { a: () => null };
  return invoke(h.a);
}

export function Nested(flag) {
  let h = { box: { a: load } };
  if (flag) h = { box: { a: () => null } };
  const alias = h.box;
  return alias.a();
}

export function Iteration() {
  let rows = [];
  rows = [1, 2];
  return rows.map(() => fetch("/rows"));
}

export function PropertyIteration(flag) {
  let h = { rows: [] };
  if (flag) h = { rows: [1] };
  return h.rows.forEach(load);
}

export function UnrelatedMember(flag) {
  let h = { a: () => null, b: load };
  if (flag) h = { a: () => null, b: load };
  return h.a();
}

export function DeferredMember(flag) {
  function later(fn) { setTimeout(fn, 100); }
  let h = { a: load };
  if (flag) h = { a: () => null };
  return later(h.a);
}

export function Bracket(flag) {
  let h = { a: load };
  if (flag) h = { a: () => null };
  return h["a"]();
}
