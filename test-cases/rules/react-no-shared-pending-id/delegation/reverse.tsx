import { useState } from "react";

export function List({ rows }) {
  const [pending, set] = useState(null);
  async function save(id) {
    set(id);
    try {
      await update(id);
    } finally {
      set(null);
      set((prev) => (prev === id ? null : prev));
    }
  }
  return rows.map((row) => <button disabled={pending === row.id} onClick={() => save(row.id)} />);
}
