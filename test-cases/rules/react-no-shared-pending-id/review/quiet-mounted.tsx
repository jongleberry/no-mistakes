import { useState } from "react";
export function List({ row }) {
  const [pending, set] = useState(null);
  async function run(id) {
    set(id);
    try {
      await update(id);
    } finally {
      set(null);
    }
  }
  const tags = row.tags.map((tag) => tag.name);
  return <button disabled={pending === row.id} onClick={() => run(row.id)} />;
}
