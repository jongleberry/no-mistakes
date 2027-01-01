import { useState } from "react";

export function List({ rows }) {
  const [pending, set] = useState(null);
  async function save(id) {
    set(id);
    try {
      await update(id);
    } finally {
      set(null);
    }
  }
  return rows.map((row) => (
    <Layer0 id={row.id} pending={pending === row.id} onClick={() => select(row.id)} />
  ));
}

function Row({ id, pending, onClick }) {
  return <button aria-pressed={pending} onClick={onClick} />;
}

function Layer0({ id: key, pending, onClick: run }) {
  return <Layer1 id={key} pending={pending} onClick={run} />;
}

function Layer1({ id: key, pending, onClick: run }) {
  return <Layer2 id={key} pending={pending} onClick={run} />;
}

function Layer2({ id: key, pending, onClick: run }) {
  return <Row id={key} pending={pending} onClick={run} />;
}
