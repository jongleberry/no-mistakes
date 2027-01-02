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
  return rows.map((row) => {
    const busy = row.id === current || pending === row.id;
    return <button disabled={busy} onClick={() => save(row.id)} />;
  });
}
