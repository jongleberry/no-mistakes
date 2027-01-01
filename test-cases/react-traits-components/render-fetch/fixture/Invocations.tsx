import { Component, useMemo, useState } from "react";

function load() { return fetch("/module"); }

export function Direct() { load(); return <div />; }
export function ArrayCall() { [1].map(() => load()); return <div />; }
export function MemoCall() { useMemo(() => load(), []); return <div />; }
export function StateCall() { useState(() => load()); return <div />; }
export function InlineCall() { (() => load())(); return <div />; }
export function LocalCall() {
  function run(fn) { fn(); }
  run(() => load());
  return <div />;
}
export function Nested() {
  const Inner = () => { fetch("/arrow"); return <div />; };
  function Child() { fetch("/function"); return <div />; }
  const parts = { Inner: () => { fetch("/member"); return <div />; } };
  return <><Inner /><Child /><parts.Inner /></>;
}
export class Mounted extends Component {
  constructor(props) { super(props); fetch("/constructor"); }
  componentDidMount() { fetch("/mounted"); }
  render() { return <div />; }
}
export function Factories() {
  const wrap = cb => () => cb();
  wrap(() => fetch("/direct"))();
  const run = wrap(() => fetch("/stored"));
  run();
  const make = cb => ({ run: () => cb() });
  make(() => fetch("/object")).run();
  return <button onClick={wrap(() => fetch("/later"))} />;
}
