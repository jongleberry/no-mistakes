import { useState } from "react";

interface Row {
  id: string;
  label: string;
}

declare function saveRow(id: string): Promise<void>;

export function HandlerGlobalLockList({ rows }: { rows: Row[] }) {
  const [pendingId, setPendingId] = useState<string | null>(null);

  async function handleSave(id: string) {
    if (pendingId !== null) return;
    setPendingId(id);
    try {
      await saveRow(id);
    } finally {
      setPendingId(null);
    }
  }

  return (
    <ul>
      {rows.map((row) => (
        <li key={row.id}>
          <button
            type="button"
            disabled={pendingId === row.id}
            onClick={() => handleSave(row.id)}
          >
            {row.label}
          </button>
        </li>
      ))}
    </ul>
  );
}
