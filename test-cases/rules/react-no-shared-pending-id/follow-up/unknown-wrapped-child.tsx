import { useState } from "react";
import { Row } from "remote";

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
  return rows.map((row) => <Row row={row} pending={pending} run={() => run(row.id)} />);
}
