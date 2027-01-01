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
  return rows.map(({ id }) => <Row busy={pending === id} run={() => run(id)} />);
}
const Row = ({ busy, run }) => <button disabled={busy} onClick={run} />;
