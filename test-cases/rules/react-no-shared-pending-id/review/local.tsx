import { useState } from "react";
export async function save(id) {
  await update(id);
  return await fetch("/status");
}

export function List({ rows }) {
  const [pending, set] = useState(null);
  async function run(id) {
    set(id);
    try {
      await save(id);
    } finally {
      set(null);
    }
  }
  return rows.map((row) => <button disabled={pending === row.id} onClick={() => run(row.id)} />);
}
