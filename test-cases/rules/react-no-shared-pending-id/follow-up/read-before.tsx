import { useState } from "react";
async function read() {
  return await fetch("/status");
}

export function List({ rows }) {
  const [pending, set] = useState(null);
  async function run(id) {
    await read();
    set(id);
    await update(id);
    set(null);
  }
  return rows.map((row) => <button disabled={pending === row.id} onClick={() => run(row.id)} />);
}
