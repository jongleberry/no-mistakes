import { useState, useTransition } from "react";

export function List({ rows }) {
  const [pending, set] = useState(null);
  const [refreshing, start] = useTransition();
  const [otherPending, other] = useTransition();
  async function run(id) {
    other(async () => {
      set(id);
      try {
        await update(id);
      } finally {
        set(null);
      }
    });
  }
  return rows.map((row) => (
    <button disabled={refreshing || pending === row.id} onClick={() => run(row.id)} />
  ));
}
