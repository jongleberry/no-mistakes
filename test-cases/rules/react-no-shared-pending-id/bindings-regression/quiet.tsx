import { useState } from "react";
import { useSave } from "external";

export function Reassigned({ rows }) {
  const [pendingId, setPendingId] = useState(null);
  async function save(id) {
    setPendingId(id);
    await update(id);
    setPendingId(null);
  }
  let current = pendingId;
  current = null;
  return rows.map(row => (
    <button key={row.id} disabled={current === row.id} onClick={() => save(row.id)} />
  ));
}

export function Serialized({ rows }) {
  const [pendingId, setPendingId] = useState(null);
  async function save(id) {
    setPendingId(id);
    await update(id);
    setPendingId(null);
  }
  const current = pendingId;
  return rows.map(row => (
    <button key={row.id} disabled={current !== null} onClick={() => save(row.id)} />
  ));
}

export function SetList({ rows }) {
  const [pendingId, setPendingId] = useState(new Set());
  async function save(id) {
    setPendingId(ids => new Set(ids).add(id));
    await update(id);
    setPendingId(ids => new Set([...ids].filter(key => key !== id)));
  }
  const current = pendingId;
  return rows.map(row => (
    <button key={row.id} disabled={current.has(row.id)} onClick={() => save(row.id)} />
  ));
}

export function Row({ row }) {
  const [pendingId, setPendingId] = useState(null);
  async function save(id) {
    setPendingId(id);
    await update(id);
    setPendingId(null);
  }
  const current = pendingId;
  return <button disabled={current === row.id} onClick={() => save(row.id)} />;
}

export function Independent() {
  const { pendingId, save } = useSave();
  const { pendingId: other, save: run } = useSave();
  return <>
    <button disabled={pendingId === "a"} onClick={() => save("a")} />
    <button disabled={pendingId === "a"} onClick={() => save("a")} />
    <button disabled={other === "b"} onClick={() => run("b")} />
  </>;
}
