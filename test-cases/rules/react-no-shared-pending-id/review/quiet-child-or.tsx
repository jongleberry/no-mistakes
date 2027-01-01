import { useState } from "react";
function Card({ busy, locked, run }) {
  return <button disabled={locked || busy} onClick={run} />;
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
  return rows.map((row) => (
    <Card
      locked={pending !== null && row.active}
      busy={pending !== null || pending === row.id}
      run={() => run(row.id)}
    />
  ));
}
