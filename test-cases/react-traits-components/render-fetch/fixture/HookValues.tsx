import React, { useEffect, useMemo, useRef, useState } from "react";

export function MemoElement() {
  const Inner = useMemo(() => () => { fetch("/memo"); return <p />; }, []);
  return <Inner />;
}
export function MemoCall() {
  const load = React.useMemo(() => () => fetch("/memo"), []);
  load();
  return <p />;
}
export function MemoLater() {
  const load = useMemo(() => () => fetch("/memo"), []);
  useEffect(() => { load(); }, [load]);
  return <button onClick={load} />;
}
export function RefElement() {
  const inner = useRef(() => { fetch("/ref"); return <p />; });
  return <inner.current />;
}
export function RefCall() {
  const load = React.useRef(() => fetch("/ref"));
  load.current();
  return <p />;
}
export function RefLater() {
  const load = useRef(() => fetch("/ref"));
  useEffect(() => { load.current(); }, []);
  return <button onClick={load.current} />;
}
export function StateElement() {
  const [Inner] = useState(() => () => { fetch("/state"); return <p />; });
  return <Inner />;
}
export function StateCall() {
  const [load] = React.useState(() => () => fetch("/state"));
  load();
  return <p />;
}
export function StateLater() {
  const [load] = useState(() => () => fetch("/state"));
  useEffect(() => { load(); }, [load]);
  return <button onClick={load} />;
}
export function MemoChoice({ flag }) {
  const Inner = useMemo(() => {
    if (flag) return () => { fetch("/maybe"); return <p />; };
    return () => <p />;
  }, [flag]);
  return <Inner />;
}
export function StateChoice({ flag }) {
  const [load] = useState(() => {
    if (flag) return () => fetch("/maybe");
    return () => {};
  });
  load();
  return <p />;
}
