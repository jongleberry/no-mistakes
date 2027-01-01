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
      disabled={pending === row.id}
      onClick={function (e) {
        e.stopPropagation();
        run(row.id);
      }}
    />
  ));
}
