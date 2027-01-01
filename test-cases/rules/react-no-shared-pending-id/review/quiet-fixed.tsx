import { useState } from "react";
export function List({ rows, fixed }) {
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
    <button disabled={pending === fixed.id} onClick={() => run(fixed.id)} />
  ));
}
