import { useState, useTransition } from "react";

function Row({ busy, run, refreshing }) {
  return <button disabled={refreshing || busy} onClick={run} />;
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
  return rows.map((row) => (
    <Row busy={pending === row.id} run={() => run(row.id)} refreshing={refreshing} />
  ));
}
