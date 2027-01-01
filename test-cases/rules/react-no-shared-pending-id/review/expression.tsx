import { useState } from "react";
export function List({ rows }) {
  const label = () => 1;
  const [pending, set] = useState(null);
  const run = async function (id) {
    set(id);
    try {
      await update(id);
    } finally {
      set(null);
    }
  };
  return rows.map((row) => <button disabled={pending === row.id} onClick={() => run(row.id)} />);
}
