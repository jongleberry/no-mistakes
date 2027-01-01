import { useState } from "react";
import { read } from "./read";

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
