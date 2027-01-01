import { useState } from "react";

export function List({ rows, current }) {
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
    <button disabled={row.id === current || pending === row.id} onClick={() => save(row.id)} />
  ));
}
