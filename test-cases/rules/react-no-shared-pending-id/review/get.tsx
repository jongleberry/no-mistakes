import { useState } from "react";

export function List({ rows, api }) {
  const [pending, set] = useState(null);
  async function run(id) {
    set(id);
    try {
      await api.get(id);
    } finally {
      set(null);
    }
  }
  return rows.map((row) => <button disabled={pending === row.id} onClick={() => run(row.id)} />);
}
