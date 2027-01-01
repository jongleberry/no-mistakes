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
    <Row id={convert(row.id)} pending={pending} onClick={() => save(row.id)} />
  ));
}

function Row({ id, pending, onClick }) {
  return <button disabled={pending === id} onClick={onClick} />;
}
