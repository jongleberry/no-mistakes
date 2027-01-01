import { useState } from "react";
export function List({ rows }) {
  const [pending, set] = useState(null);
  async function run(id) {
    await update(id);
    set(id);
    await delay(2000);
    set(null);
  }
  return rows.map((row) => <button disabled={pending === row.id} onClick={() => run(row.id)} />);
}
