import { useState, useTransition } from "react";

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
  const [refreshing] = useTransition();
  const busy = pending !== null || refreshing;
  return rows.map((row) => <Row busy={busy} pending={pending} row={row} run={run} />);
}
function Row({ busy, pending, row, run }) {
  return <button disabled={busy || pending === row.id} onClick={() => run(row.id)} />;
}
