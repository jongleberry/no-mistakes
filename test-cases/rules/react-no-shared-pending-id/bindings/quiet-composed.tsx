import { useState, useTransition } from "react";

function useActions() {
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
  const busy = refreshing || pending !== null;
  return { pending, busy, run };
}
export function List({ rows }) {
  const { pending, busy, run } = useActions();
  return rows.map(({ id }) => <Row busy={busy || pending === id} run={() => run(id)} />);
}
function Row({ busy, run }) {
  return <button disabled={busy} onClick={run} />;
}
