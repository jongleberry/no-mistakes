import { useState } from "react";

export function Row({ row }) {
  const [pending, set] = useState(null);
  async function save(id) {
    set(id);
    try {
      await update(id);
    } finally {
      set(null);
    }
  }
  return <button disabled={pending === row.id} onClick={() => save(row.id)} />;
}

export function List({ rows }) {
  return rows.map((row) => <Row row={row} />);
}
