import { useState } from "react";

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
  return rows.map(({ label, ...rest }) => (
    <button disabled={pending === rest.id} onClick={() => run(rest.id)} />
  ));
}
