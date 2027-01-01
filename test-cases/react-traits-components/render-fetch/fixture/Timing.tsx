import { useCallback, useEffect, useLayoutEffect, useMemo, useState } from "react";

export function Form() {
  async function handleSubmit() {
    await fetch("/save");
  }
  return <form onSubmit={handleSubmit} />;
}
export function Button() {
  return <button onClick={() => fetch("/clicked")} />;
}
export function Cached() {
  const save = useCallback(() => fetch("/cached"), []);
  return <button onClick={save} />;
}
export function List() {
  return <>{[1].map(() => fetch("/map"))}</>;
}
export function Memoized() {
  return <>{useMemo(() => fetch("/memo"), [])}</>;
}
export function Initial() {
  const [data] = useState(() => fetch("/state"));
  return <>{data}</>;
}
export function Immediate() {
  function run(fn) { return fn(); }
  return <>{run(() => fetch("/run"))}</>;
}
export function Deferred({ form }) {
  useEffect(() => { fetch("/effect"); }, []);
  useLayoutEffect(() => { fetch("/layout"); }, []);
  setTimeout(() => fetch("/timer"), 1);
  Promise.resolve().then(() => fetch("/then"));
  const later = () => fetch("/passed");
  function factory() { return () => fetch("/returned"); }
  return <form onSubmit={form.handleSubmit(() => fetch("/submit"))}>
    <button onClick={factory()} onFocus={later} />
  </form>;
}
export function Eager() {
  fetch("/body");
  const load = () => fetch("/local");
  const alias = load;
  [1].forEach(() => alias());
  const now = useCallback(() => fetch("/called"), []);
  now();
  (() => fetch("/iife"))();
  [1].filter(() => fetch("/filter"));
  [1].forEach(() => fetch("/each"));
  return <div />;
}
