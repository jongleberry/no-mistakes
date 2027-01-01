import { useState } from "react";

export function List({ rows }) {
  const [pending, set] = useState(new Set());
  async function save(id) {
    set((prev) => new Set(prev).add(id));
    try {
      await update(id);
    } finally {
      set((prev) => {
        const next = new Set(prev);
        next.delete(id);
        return next;
      });
    }
  }
  return rows.map((row) => <button disabled={pending.has(row.id)} onClick={() => save(row.id)} />);
}
