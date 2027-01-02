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

export function Direct({ rows }) {
  const [pendingId, setPendingId] = useState(null);
  async function save(id) {
    setPendingId(id);
    await update(id);
    setPendingId(null);
  }
  const current = pendingId;
  return rows.map(row => (
    <button key={row.id} disabled={current === row.id} onClick={() => save(row.id)} />
  ));
}

export function Chain({ rows }) {
  const [pendingId, setPendingId] = useState(null);
  async function save(id) {
    setPendingId(id);
    await update(id);
    setPendingId(null);
  }
  const first = pendingId;
  const current = first;
  return rows.map(row => (
    <button key={row.id} disabled={current === row.id} onClick={() => save(row.id)} />
  ));
}

export function Hook({ rows }) {
  const { pendingId, save } = useSave();
  const current = pendingId;
  return rows.map(row => (
    <button key={row.id} disabled={current === row.id} onClick={() => save(row.id)} />
  ));
}

export function Parent({ rows }) {
  const [pendingId, setPendingId] = useState(null);
  async function save(id) {
    setPendingId(id);
    await update(id);
    setPendingId(null);
  }
  return <List rows={rows} pendingId={pendingId} save={save} />;
}

function List({ rows, pendingId, save }) {
  const current = pendingId;
  return rows.map(row => (
    <button key={row.id} disabled={current === row.id} onClick={() => save(row.id)} />
  ));
}
