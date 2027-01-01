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
  return rows.map((row) => <Item row={row} pending={pending} run={run} />);
}
function Item({ row, pending, run }) {
  const { id } = row;
  return <button disabled={pending === id} onClick={() => run(id)} />;
}
