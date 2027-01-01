import { useState } from "react";

export function List({ rows }) {
  const [pending, set] = useState(null);
  const [selected, setSelected] = useState(null);
  async function save(id) {
    set(id);
    try {
      await update(id);
    } finally {
      set(null);
    }
  }
  return rows.map((row) => (
    <Row busy={row.id === selected || pending === row.id} onClick={() => save(row.id)} />
  ));
}

function Row({ busy, onClick }) {
  return <button disabled={busy} onClick={onClick} />;
}
