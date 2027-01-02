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
  return rows.map((row) => (
    <button
      aria-disabled={pending !== null}
      disabled={pending === row.id}
      onClick={() => run(row.id)}
    />
  ));
}
