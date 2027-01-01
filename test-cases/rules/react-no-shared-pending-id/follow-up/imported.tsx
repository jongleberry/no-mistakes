import { useState } from "react";
import { save } from "remote";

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
  return rows.map((row) => (
    <button disabled={pending === row.id} onClick={() => save(row.id, set)} />
  ));
}
