import { useCallback, useEffect } from "react";

function load() {
  return fetch("/callback");
}

function empty() {
  return null;
}

function makeLoader() {
  return () => load();
}

function wrap(fn) {
  return () => fn();
}

export function DirectRef() {
  const go = useCallback(load, []);
  return go();
}

export function FactoryCall() {
  const go = useCallback(makeLoader(), []);
  return go();
}

export function Aliased() {
  const alias = load;
  const go = useCallback(alias, []);
  const run = go;
  return run();
}

export function Conditional(flag) {
  const go = useCallback(flag ? load : empty, []);
  return go();
}

export function ReassignedInput(flag) {
  let fn = load;
  if (flag) fn = empty;
  const go = useCallback(fn, []);
  return go();
}

export function ReassignedBinding(flag) {
  let go = useCallback(load, []);
  if (flag) go = empty;
  return go();
}

export function AssignedUseCallback(flag) {
  let go = empty;
  if (flag) go = useCallback(load, []);
  return go();
}

export function ShadowedLocal() {
  const go = useCallback(load, []);
  function inner() {
    const go = useCallback(empty, []);
    return go();
  }
  return inner();
}

export function ShadowedInHelper() {
  const go = useCallback(load, []);
  function helper() {
    function load() {
      return null;
    }
    return go();
  }
  return helper();
}

export function WrappedFactory() {
  const go = useCallback(wrap(load), []);
  return go();
}

export function WrappedCall() {
  const go = useCallback(load, []);
  const run = () => go();
  return run();
}

export function WrappedHelper() {
  function invoke(cb) {
    return cb();
  }
  const go = useCallback(load, []);
  return invoke(go);
}

export function DeferredEvent() {
  const go = useCallback(load, []);
  return <button onClick={go}>Go</button>;
}

export function DeferredEffect() {
  const go = useCallback(load, []);
  useEffect(() => {
    go();
  }, [go]);
  return null;
}
