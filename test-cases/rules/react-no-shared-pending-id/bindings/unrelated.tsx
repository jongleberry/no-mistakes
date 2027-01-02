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
  const [loading] = useTransition();
  const busy = refreshing || loading;
  return { pending, busy, run };
}
export function List({ rows }) {
  const { pending, busy, run } = useActions();
  return rows.map((row) => (
    <button disabled={busy || pending === row.id} onClick={() => run(row.id)} />
  ));
}
