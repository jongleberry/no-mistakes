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
  return rows.map(function ([, { id: key = 0 }]) {
    return <button disabled={pending === key} onClick={() => run(key)} />;
  });
}
