import { useState, useTransition } from "react";

function Row({ row, pending, run, refreshing }) {
  return <button disabled={refreshing || pending === row.id} onClick={() => run(row.id)} />;
}
export function List({ rows }) {
  const [pending, set] = useState(null);
  const [refreshing, start] = useTransition();
  async function run(id) {
    start(async () => {
      set(id);
      try {
        await update(id);
      } finally {
        set(null);
      }
    });
  }
  return rows.map((row) => <Row row={row} pending={pending} run={run} refreshing={refreshing} />);
}
