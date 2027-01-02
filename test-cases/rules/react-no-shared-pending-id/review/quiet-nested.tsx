import { useState } from "react";
export function List({ rows }) {
  const [pending, set] = useState(null);
  async function run(id) {
    set(id);
    await update(id);
    later(() => set(null));
  }
  return rows.map((row) => <button disabled={pending === row.id} onClick={() => run(row.id)} />);
}
