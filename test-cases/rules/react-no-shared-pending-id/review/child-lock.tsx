import { useState } from "react";
function useOne() {
  const [pending, set] = useState(null);
  async function run(id) {
    set(id);
    try {
      await update(id);
    } finally {
      set(null);
    }
  }
  return { pending, run };
}
function useTwo() {
  const [pending, set] = useState(null);
  async function run(id) {
    set(id);
    try {
      await update(id);
    } finally {
      set(null);
    }
  }
  return { pending, run };
}
function Card({ row, pending, locked, run }) {
  return <button disabled={locked || pending === row.id} onClick={() => run(row.id)} />;
}
export function List({ rows }) {
  const { pending, run } = useOne();
  const { pending: other } = useTwo();
  return rows.map((row) => <Card row={row} pending={pending} locked={other !== null} run={run} />);
}
