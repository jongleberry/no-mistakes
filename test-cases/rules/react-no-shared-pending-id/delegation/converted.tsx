import { useState } from "react";

export function List({ rows }) {
  const [pending, set] = useState(null);
  async function save(id) {
    set(String(id));
    try {
      await update(id);
    } finally {
      set(null);
    }
  }
  return rows.map((row) => <button disabled={pending === row.id} onClick={() => save(row.id)} />);
}
