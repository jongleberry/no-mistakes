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
  function renderRow({ id }) {
    return <button disabled={pending === id} onClick={() => run(id)} />;
  }
  return rows.map(renderRow);
}
