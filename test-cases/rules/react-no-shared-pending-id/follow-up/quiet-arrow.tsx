import { useState } from "react";

const Row = ({ row, pending, run }) => (
  <button disabled={pending !== null || pending === row.id} onClick={() => run(row.id)} />
);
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
