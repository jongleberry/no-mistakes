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
  const renderRow = (row) => <button disabled={pending === row.id} onClick={() => run(row.id)} />;
  return rows.map(renderRow);
}
