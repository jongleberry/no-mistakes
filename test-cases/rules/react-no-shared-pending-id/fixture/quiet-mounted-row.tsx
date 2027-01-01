import { useState } from "react";

interface Row {
  id: string;
  label: string;
}

declare function saveRow(id: string): Promise<void>;

function MountedRow({ row }: { row: Row }) {
  const [pendingId, setPendingId] = useState<string | null>(null);

  async function handleSave(id: string) {
    setPendingId(id);
    try {
      await saveRow(id);
    } finally {
      setPendingId(null);
    }
  }

  return (
    <li>
      <button
        type="button"
        disabled={pendingId === row.id}
        onClick={() => handleSave(row.id)}
      >
        {row.label}
      </button>
    </li>
  );
}

export function MountedRowList({ rows }: { rows: Row[] }) {
  return (
    <ul>
      {rows.map((row) => (
        <MountedRow key={row.id} row={row} />
      ))}
    </ul>
  );
}
