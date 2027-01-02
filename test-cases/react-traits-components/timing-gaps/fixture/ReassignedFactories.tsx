function load() {
  return fetch("/factory");
}

function makeA() {
  return () => load();
}

function makeB() {
  return () => null;
}

export function FactoryTwoWrites(flag) {
  let f = () => () => load();
  if (flag) f = () => () => null;
  return f()();
}

export function FactoryThreeWrites(first, second) {
  let f = () => () => load();
  if (first) f = () => () => null;
  if (second) f = () => () => null;
  return f()();
}

export function AliasedFactory(flag) {
  let f = () => () => load();
  if (flag) f = () => () => null;
  const g = f;
  return g()();
}

export function AliasedProduct(flag) {
  let f = () => () => load();
  if (flag) f = () => () => null;
  const run = f();
  return run();
}

export function ConditionalFactory(flag) {
  return (flag ? makeA : makeB)()();
}

export function ReassignedMemberFactory(flag) {
  let box = { make: () => () => load() };
  if (flag) box = { make: () => () => null };
  return box.make()();
}

export function ShadowedFactory(flag) {
  let f = () => () => load();
  if (flag) f = () => () => null;
  function inner() {
    const f = () => () => null;
    return f()();
  }
  return inner();
}

export function FactoryWithArg(flag) {
  let f = (cb) => () => cb();
  if (flag) f = (_cb) => () => null;
  return f(load)();
}

export function WrappedFactory(flag) {
  let f = () => () => load();
  if (flag) f = () => () => null;
  const run = () => f()();
  return run();
}

export function DeferredFactory(flag) {
  let f = () => () => load();
  if (flag) f = () => () => null;
  return <button onClick={f()}>Go</button>;
}
