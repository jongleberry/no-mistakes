function load() {
  return fetch("/inline");
}

function empty() {
  return null;
}

export function Earlier(first, second) {
  let fn = () => load();
  if (first) fn = () => null;
  if (second) fn = () => null;
  return fn();
}

export function NamedThreeWrites(first, second) {
  let fn = load;
  if (first) fn = empty;
  if (second) fn = empty;
  return fn();
}

export function FourWrites(a, b, c) {
  let fn = () => load();
  if (a) fn = () => null;
  if (b) fn = () => null;
  if (c) fn = () => null;
  return fn();
}

export function DeclaredReassigned(first, second) {
  function g() {
    return load();
  }
  if (first) g = () => null;
  if (second) g = () => null;
  return g();
}

export function EarlierWithArg(first, second) {
  let fn = (cb) => cb();
  if (first) fn = (_cb) => null;
  if (second) fn = (_cb) => null;
  return fn(load);
}

export function Aliased(first, second) {
  let fn = () => load();
  if (first) fn = () => null;
  if (second) fn = () => null;
  const run = fn;
  return run();
}

export function Conditional(first, second) {
  let fn = () => load();
  if (first) fn = () => null;
  if (second) fn = () => null;
  const chosen = first ? fn : empty;
  return chosen();
}

export function ShadowedQuiet(first, second) {
  let fn = () => load();
  if (first) fn = () => null;
  if (second) fn = () => null;
  function inner() {
    const fn = () => null;
    return fn();
  }
  return inner();
}

export function ShadowedOuterLoad(first, second) {
  let fn = () => load();
  if (first) fn = () => null;
  if (second) fn = () => null;
  function helper() {
    const load = () => null;
    return fn();
  }
  return helper();
}

export function WrappedArrow(first, second) {
  let fn = () => load();
  if (first) fn = () => null;
  if (second) fn = () => null;
  const run = () => fn();
  return run();
}

export function WrappedHelper(first, second) {
  function invoke(cb) {
    return cb();
  }
  let fn = () => load();
  if (first) fn = () => null;
  if (second) fn = () => null;
  return invoke(fn);
}

export function WrappedOpaque(first, second, consume) {
  let fn = () => load();
  if (first) fn = () => null;
  if (second) fn = () => null;
  return consume(fn);
}

export function DeferredEvent(first, second) {
  let fn = () => load();
  if (first) fn = () => null;
  if (second) fn = () => null;
  return <button onClick={fn}>Go</button>;
}

export function DeferredInline(first, second) {
  let fn = () => fetch("/deferred");
  if (first) fn = () => null;
  if (second) fn = () => null;
  return <button onClick={fn}>Go</button>;
}

export function DeferredArgHelper(first, second) {
  let fn = (cb) => setTimeout(cb, 100);
  if (first) fn = (_cb) => null;
  if (second) fn = (_cb) => null;
  return fn(load);
}
