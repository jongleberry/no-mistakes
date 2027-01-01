import { useState } from "react";
export function List({ rows }) {
  const [pending, set] = useState(null);
  async function run(id) {
    set(id);
    try {
      await update(id);
    } finally {
      set(null);
    }
  }
  const busy = pending !== null;
  return rows.map((row) => (
    <button disabled={busy && pending === row.id} onClick={() => run(row.id)} />
  ));
}
