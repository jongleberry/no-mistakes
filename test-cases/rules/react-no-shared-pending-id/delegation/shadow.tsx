import { useState } from "react";

function Boolean() {
  const [pending, set] = useState(null);
  async function save(id) {
    set(id);
    await update(id);
    set(null);
  }
  return { pending, save };
}

export function List({ rows }) {
  const { pending, save } = Boolean();
  return rows.map((row) => <button disabled={pending === row.id} onClick={() => save(row.id)} />);
}
