import { useState } from "react";
async function read() {
  return await fetch("/status");
}
export function List({ rows, trpc }) {
  const [pending, set] = useState(null);
  async function run(id) {
    set(id);
    try {
      await read();
      await trpc.item.update.mutate(id);
    } finally {
      set(null);
    }
  }
  return rows.map((row) => <button disabled={pending === row.id} onClick={() => run(row.id)} />);
}
