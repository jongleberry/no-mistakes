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

function empty() { return null; }

export function DirectResult(flag) {
  let h = { a: empty };
  if (flag) h = { a: load };
  function pick() { return h.a; }
  function invoke(fn) { return fn(); }
  return invoke(pick());
}

export function AliasedResult(flag) {
  let h = { a: empty };
  if (flag) h = { a: load };
  function pick() { return h.a; }
  function invoke(fn) { return fn(); }
  const fn = pick();
  return invoke(fn);
}

export function SecondArgument(flag) {
  let h = { a: empty };
  if (flag) h = { a: load };
  function pick() { return h.a; }
  function invoke(_, fn) { return fn(); }
  return invoke(null, pick());
}

export function MethodArgument(flag) {
  let h = { a: empty };
  if (flag) h = { a: load };
  function pick() { return h.a; }
  const runner = { invoke(fn) { return fn(); } };
  return runner.invoke(pick());
}

export function RenderProp(flag) {
  let h = { a: empty };
  if (flag) h = { a: load };
  function pick() { return h.a; }
  return <View render={pick()} />;
}

export function RenderedResult(flag) {
  let h = { a: empty };
  if (flag) h = { a: load };
  function pick() { return h.a; }
  function show(Item) { return <Item />; }
  return show(pick());
}

export function ConditionalArgument(flag) {
  let h = { a: empty };
  if (flag) h = { a: load };
  function pick() { return h.a; }
  function invoke(fn) { return fn(); }
  return invoke(flag ? pick() : empty);
}

export function LogicalArgument(flag) {
  let h = { a: empty };
  if (flag) h = { a: load };
  function pick() { return h.a; }
  function invoke(fn) { return fn(); }
  return invoke(pick() || empty);
}

export function DeferredResult(flag) {
  let h = { a: empty };
  if (flag) h = { a: load };
  function pick() { return h.a; }
  function later(fn) { setTimeout(fn, 100); }
  return later(pick());
}

export function UnusedResult(flag) {
  let h = { a: empty };
  if (flag) h = { a: load };
  function pick() { return h.a; }
  function ignore(fn) { return null; }
  return ignore(pick());
}

export function RefResult() {
  function invoke(ref) { return ref.current(); }
  return invoke(useRef(load));
}
