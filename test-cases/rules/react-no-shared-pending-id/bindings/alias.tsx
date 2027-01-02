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
  return rows.map((row) => {
    const id = row.id;
    return <button disabled={pending === id} onClick={() => run(row.id)} />;
  });
}
