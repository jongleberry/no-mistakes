import { useState } from "react";
function Card({ busy, run }) {
  return <button disabled={busy} onClick={run} />;
}
export function List({ rows }) {
  const [pending, set] = useState(null);
  return rows.map((row) => (
    <Card
      busy={pending === row.id}
      run={async () => {
        set(row.id);
        try {
          await update(row.id);
        } finally {
          set(null);
        }
      }}
    />
  ));
}
