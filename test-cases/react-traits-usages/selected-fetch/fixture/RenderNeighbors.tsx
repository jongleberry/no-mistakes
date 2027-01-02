function load() { return fetch("/neighbor"); }
function empty() { return null; }

export function PanelPage(flag) {
  const Rows = () => { load(); return null; };
  let C = { Panel: empty };
  if (flag) C = { Panel: Rows };
  function show(Item) { return <Item.Panel />; }
  return show(C);
}

export function Sibling(flag) {
  let C = { Panel: empty, Other: load };
  if (flag) C = { Panel: empty, Other: load };
  function show(Item) { return <Item.Panel />; }
  return show(C);
}

export function Factory(flag) {
  function choose(fn) { if (flag) return fn; return empty; }
  function pick() { if (flag) return choose(load); return choose(empty); }
  return pick()();
}

export function ThreeWrites(flag) {
  let h = { a: empty };
  h = { a: empty };
  if (flag) h = { a: load };
  return h.a();
}

export function DefaultParameter(flag) {
  let h = { a: empty };
  if (flag) h = { a: load };
  function invoke(fn = h.a) { return fn(); }
  return invoke();
}

export function Nested(flag) {
  let h = { box: { a: empty, b: empty } };
  if (flag) h = { box: { a: load, b: empty } };
  function pick() { if (flag) return h.box.a; return h.box.b; }
  return pick()();
}

export function Cycle(flag) {
  let h = { a: empty, next: { a: load } };
  if (flag) h = h.next;
  return h.a();
}
