import { useState } from "react";

export function List({ rows, threads }) {
  const [pending, set] = useState(null);
  async function run(id) {
    set(id);
    try {
      await threads.resolve(id);
    } finally {
      set(null);
    }
  }
  return rows.map((row) => <button disabled={pending === row.id} onClick={() => run(row.id)} />);
}
