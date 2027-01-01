import { useState } from "react";

const Row = ({ row, pending, run }) => (
  <button disabled={pending === row.id} onClick={() => run(row.id)} />
);
const Bridge = ({ row, pending, run }) => <Row row={row} pending={pending} run={run} />;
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
  return rows.map((row) => <Bridge row={row} pending={pending} run={run} />);
}
