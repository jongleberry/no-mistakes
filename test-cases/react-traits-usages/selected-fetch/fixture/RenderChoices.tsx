function load() { return fetch("/x"); }

export function Pick(flag) {
  let h = { a: () => null, b: () => null };
  if (flag) h = { a: load, b: () => null };
  function pick() { if (flag) return h.a; return h.b; }
  const fn = pick();
  return fn();
}

export function Page(flag) {
  const Rows = () => { load(); return null; };
  let C = () => null;
  C = Empty;
  if (flag) C = Rows;
  function show(Item) { return <Item />; }
  return show(C);
}
function Empty() { return null; }
