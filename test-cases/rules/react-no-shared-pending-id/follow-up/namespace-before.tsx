import { useState } from "react";
import * as api from "./read";

export function List({ rows }) {
  const [pending, set] = useState(null);
  async function run(id) {
    await api.read();
    set(id);
    await update(id);
    set(null);
  }
  return rows.map((row) => <button disabled={pending === row.id} onClick={() => run(row.id)} />);
}
