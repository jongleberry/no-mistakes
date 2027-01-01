import { useState } from "react";

export function List({ rows }) {
  const [pending, set] = useState(null);
  const run = (id) => async () => {
    set(id);
    try {
      await update(id);
    } finally {
      set(null);
    }
  };
  return rows.map((row) => <button disabled={pending === row.id} onClick={run(row.id)} />);
}
