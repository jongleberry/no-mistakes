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
  return rows.map(([first, ...others]) => (
    <button disabled={pending === others.length} onClick={() => run(others.length)} />
  ));
}
