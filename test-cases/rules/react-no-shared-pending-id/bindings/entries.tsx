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
  return Object.entries(rows).map(([key, value]) => (
    <div key={key}>
      <button disabled={pending === value.id} onClick={() => run(value.id)} />
    </div>
  ));
}
