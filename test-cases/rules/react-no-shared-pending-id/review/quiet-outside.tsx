import { useState } from "react";
async function read() {
  return await fetch("/status");
}
export function List({ rows, api }) {
  const [pending, set] = useState(null);
  async function run(id) {
    set(id);
    try {
      await read();
    } finally {
      set(null);
      await api.update(id);
    }
  }
  return rows.map((row) => <button disabled={pending === row.id} onClick={() => run(row.id)} />);
}
