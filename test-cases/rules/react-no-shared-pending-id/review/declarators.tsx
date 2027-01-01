import { useState } from "react";
export const label = () => 1,
  List = ({ rows }) => {
    const [pending, set] = useState(null);
    async function run(id) {
      set(id);
      try {
        await update(id);
      } finally {
        set(null);
      }
    }
    return rows.map((row) => <button disabled={pending === row.id} onClick={() => run(row.id)} />);
  };
