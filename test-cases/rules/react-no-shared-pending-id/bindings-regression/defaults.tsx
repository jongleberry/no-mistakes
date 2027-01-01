import { useState } from "react";

function useSave() {
  const [pendingId, setPendingId] = useState(null);
  async function save(id) {
    setPendingId(id);
    await update(id);
    setPendingId(null);
  }
  return { pendingId, save };
}

function useTuple() {
  const [pendingId, setPendingId] = useState(null);
  async function save(id) {
    setPendingId(id);
    await update(id);
    setPendingId(null);
  }
  return [pendingId, save];
}

export function ObjectList({ rows }) {
  const { pendingId: current = null, save } = useSave();
  return rows.map(row => (
    <button key={row.id} disabled={current === row.id} onClick={() => save(row.id)} />
  ));
}

export function ArrayList({ rows }) {
  const [current = null, save] = useTuple();
  return rows.map(row => (
    <button key={row.id} disabled={current === row.id} onClick={() => save(row.id)} />
  ));
}
