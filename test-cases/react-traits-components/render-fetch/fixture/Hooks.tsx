import React, { useCallback, useEffect, useInsertionEffect, useLayoutEffect, useMemo } from "react";

export function Dependencies() {
  const go = useCallback(() => fetch("/later"), []);
  useEffect(() => { go(); }, [go]);
  React.useEffect(() => { go(); }, [go]);
  useLayoutEffect(() => { go(); }, [go]);
  useInsertionEffect(() => { go(); }, [go]);
  const click = useCallback(() => go(), [go]);
  const label = useMemo(() => "Go", [go]);
  return <button onClick={click}>{label}</button>;
}

export function Controls() {
  return <form action={() => fetch("/form")}>
    <div ref={(el) => { fetch("/ref"); }} />
    <button formAction={() => fetch("/button")} />
    <input formAction={() => fetch("/input")} />
  </form>;
}

export function AlsoCalled() {
  const go = React.useCallback(() => fetch("/called"), []);
  React.useEffect(() => { go(); }, [go]);
  React.useMemo(() => go(), [go]);
  useEffect(() => {}, [fetch("/evaluated")]);
  return <form action={go}><button ref={go} formAction={go} /></form>;
}

export function CustomRef() { return <Panel ref={() => fetch("/ref")} />; }
export function CustomAction() { return <Panel action={() => fetch("/action")} />; }
export function CustomFormAction() { return <Panel formAction={() => fetch("/formAction")} />; }
export function OtherArray() {
  const go = () => fetch("/other");
  useThing(null, [go]);
  return <div />;
}
