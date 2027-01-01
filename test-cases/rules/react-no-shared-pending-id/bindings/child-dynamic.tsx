import { useState } from "react";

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
  return rows.map((row) => <Row busy={pending === row[field]} run={() => run(row[field])} />);
}
const Row = ({ busy, run }) => <button disabled={busy} onClick={run} />;
