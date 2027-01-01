import { useState } from "react";
import { useRemote } from "remote";
export function List({ rows }) {
  const [pending, set] = useState(null);
  const { run } = useRemote();
  return rows.map((row) => <button disabled={pending === row.id} onClick={() => run(row.id)} />);
}
