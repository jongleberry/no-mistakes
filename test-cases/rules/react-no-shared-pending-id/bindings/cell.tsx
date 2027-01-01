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
  const columns = [
    {
      cell: ({ row }) => (
        <button disabled={pending === row.original.id} onClick={() => run(row.original.id)} />
      ),
    },
  ];
  return <Table data={rows} columns={columns} />;
}
