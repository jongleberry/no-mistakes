import { useState } from "react";
function useOne() {
  const [pending, set] = useState(null);
  async function run(id) {
    set(id);
    try {
      await update(id);
    } finally {
      set(null);
    }
  }
  return { pending, run };
}
function useTwo() {
  const [pending, set] = useState(null);
  async function run(id) {
    set(id);
    try {
      await update(id);
    } finally {
      set(null);
    }
  }
  return { pending, run };
}
export function List({ rows }) {
  const { pending } = useOne();
  const { run } = useOne();
  return rows.map((row) => <button disabled={pending === row.id} onClick={() => run(row.id)} />);
}
