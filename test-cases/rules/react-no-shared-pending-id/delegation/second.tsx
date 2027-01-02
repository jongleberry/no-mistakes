import { useState } from "react";

export function List({ rows, current }) {
  const [pending, set] = useState(null);
  async function save(event, id) {
    set(id);
    try {
      await update(id);
    } finally {
      set(null);
    }
  }
  return rows.map((row) => (
    <Row id={row.id} pending={pending} onClick={() => save(current, row.id)} />
  ));
}

function Row({ id, pending, onClick }) {
  return <button disabled={pending === id} onClick={onClick} />;
}
