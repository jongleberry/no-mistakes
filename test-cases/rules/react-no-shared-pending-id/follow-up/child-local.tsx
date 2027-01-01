import { useState, useTransition } from "react";

function Row({ row, pending, run }) {
  const [refreshing, start] = useTransition();
  return <button disabled={refreshing || pending === row.id} onClick={() => run(row.id)} />;
}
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
  return rows.map((row) => <Row row={row} pending={pending} run={run} />);
}
